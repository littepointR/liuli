//! A calendar editor with separate draft and committed dates.
use crate::{
    ButtonVariant, CalendarDate, CalendarState, Theme, ThemedUi, calendar, paint_calendar,
};
use liuli::prelude::*;

/// Reserve nine consecutive keys starting at the field key.
pub struct DateField {
    pub key: Key,
    committed: CalendarDate,
    calendar: CalendarState,
    open: bool,
    period_key: Option<Key>,
    period: Period,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Period {
    Days,
    Years(u16),
    Months(u16),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DateFieldEvent {
    Unhandled,
    Updated,
    Committed(CalendarDate),
    Cancelled,
}

pub struct DateFieldLabels<'a> {
    pub previous_year: &'a str,
    pub next_year: &'a str,
    pub cancel: &'a str,
    pub confirm: &'a str,
}

impl DateField {
    pub const fn new(key: Key, calendar: CalendarState) -> Self {
        Self {
            key,
            committed: calendar.selected,
            calendar,
            open: false,
            period_key: None,
            period: Period::Days,
        }
    }

    /// Enable direct year and month selection. Reserve 16 consecutive keys starting at `key`.
    pub const fn with_period_picker(mut self, key: Key) -> Self {
        self.period_key = Some(key);
        self
    }

    fn bounds(&self) -> (CalendarDate, CalendarDate) {
        (
            self.calendar.min.unwrap_or(CalendarDate::new(1900, 1, 1)),
            self.calendar.max.unwrap_or(CalendarDate::new(2199, 12, 31)),
        )
    }

    // Each page lists at most twelve years, followed by the valid months in that year.
    fn period_action(&mut self, key: Key, action: UiAction) -> bool {
        let id = action.key.0.wrapping_sub(key.0);
        if id > 15 || action.kind != ActionKind::Activate {
            return false;
        }
        let (min, max) = self.bounds();
        if min > max {
            return false;
        }
        let first = |year: u16| min.year + (year.clamp(min.year, max.year) - min.year) / 12 * 12;
        self.period = match (self.period, id) {
            (Period::Days, 0) => Period::Years(first(self.calendar.view_year)),
            (Period::Years(start), 1) => Period::Years(start.saturating_sub(12).max(min.year)),
            (Period::Years(start), 2) => Period::Years((start + 12).min(first(max.year))),
            (Period::Years(start), 3..=14) if start + id as u16 - 3 <= max.year => {
                Period::Months(start + id as u16 - 3)
            }
            (Period::Months(year), 3..=14) => {
                let month = (id - 2) as u8;
                if (year, month) < (min.year, min.month) || (year, month) > (max.year, max.month) {
                    return false;
                }
                let day =
                    CalendarDate::new(year, month, self.calendar.selected.day).clamped(min, max);
                self.calendar.select_date(day);
                Period::Days
            }
            _ => return false,
        };
        true
    }

    pub const fn value(&self) -> CalendarDate {
        self.committed
    }
    pub const fn is_open(&self) -> bool {
        self.open
    }
    /// State used to draw the day grid and the current year/month heading.
    pub fn calendar(&self) -> &CalendarState {
        &self.calendar
    }

    /// The mounted day grid; year/month choice pages have a different structure.
    pub fn open_calendar(&self) -> Option<&CalendarState> {
        (self.open && self.period == Period::Days).then_some(&self.calendar)
    }

    pub fn calendar_key(&self) -> Key {
        self.key.sub(3)
    }
    pub fn draft(&self) -> Option<CalendarDate> {
        self.open.then_some(self.calendar.selected)
    }

    pub fn on_action(&mut self, action: UiAction) -> DateFieldEvent {
        let id = action.key.0.wrapping_sub(self.key.0);
        if !self.open {
            if id != 0 || action.kind != ActionKind::Activate {
                return DateFieldEvent::Unhandled;
            }
            self.calendar.select_date(self.committed);
            self.period = Period::Days;
            self.open = true;
            return DateFieldEvent::Updated;
        }
        if let Some(key) = self.period_key {
            if self.period_action(key, action) {
                return DateFieldEvent::Updated;
            }
            if action.kind == ActionKind::Dismiss && action.key.0.wrapping_sub(key.0) < 16 {
                self.open = false;
                return DateFieldEvent::Cancelled;
            }
        }
        match (id, action.kind) {
            (1..=8, ActionKind::Dismiss) | (7, ActionKind::Activate) => {
                self.open = false;
                DateFieldEvent::Cancelled
            }
            _ if self.period != Period::Days => DateFieldEvent::Unhandled,
            (8, ActionKind::Activate) => {
                self.open = false;
                self.committed = self.calendar.selected;
                DateFieldEvent::Committed(self.committed)
            }
            (3, _) if self.calendar.on_action(action) => DateFieldEvent::Updated,
            (5 | 6, ActionKind::Activate) => {
                self.calendar.shift_month(if id == 5 { -12 } else { 12 });
                DateFieldEvent::Updated
            }
            _ => DateFieldEvent::Unhandled,
        }
    }

    pub fn on_pointer(&mut self, key: Key, ev: PointerEvent) -> bool {
        self.open
            && self.period == Period::Days
            && key == self.calendar_key()
            && self.calendar.on_pointer(ev.size, ev)
    }

    pub fn field(&self, ui: &mut ThemedUi<'_, '_, '_>) -> Result<(), BuildError> {
        let date = self.value();
        let label = ui.raw().text_fmt(format_args!(
            "{:04}-{:02}-{:02}",
            date.year, date.month, date.day
        ))?;
        ui.button(self.key, label, IconKind::None, ButtonVariant::Secondary)
    }

    fn choose_period(
        &self,
        ui: &mut ThemedUi<'_, '_, '_>,
        key: Key,
        theme: Theme,
    ) -> Result<(), BuildError> {
        let (min, max) = self.bounds();
        ui.wrap(
            key.sub(15),
            NodeProps::new()
                .width(Length::Fill(1))
                .height(Length::Content),
            |ui| {
                let mut button = |id, label| {
                    ui.raw()
                        .button(
                            key.sub(id),
                            theme
                                .button(ButtonVariant::Secondary)
                                .text(label)
                                .width(Length::Content),
                        )
                        .map(|_| ())
                };
                // Use the same wrap constraints for translated layouts and narrow viewports.
                let year_page = match self.period {
                    Period::Years(start) => Some(start),
                    Period::Months(_) => None,
                    Period::Days => Some((min.year + 12).min(max.year)), // scene planning samples both arrows
                };
                if let Some(start) = year_page {
                    if start > min.year {
                        button(1, TextRef::Static("<"))?;
                    }
                    if start + 12 <= max.year {
                        button(2, TextRef::Static(">"))?;
                    }
                }
                for index in 0..12u16 {
                    let value = if let Some(start) = year_page {
                        let year = start + index;
                        if year > max.year {
                            continue;
                        }
                        year
                    } else {
                        let Period::Months(year) = self.period else {
                            unreachable!()
                        };
                        let month = (index + 1) as u8;
                        if (year, month) < (min.year, min.month)
                            || (year, month) > (max.year, max.month)
                        {
                            continue;
                        }
                        u16::from(month)
                    };
                    let text = ui.raw().text_fmt(format_args!("{value:02}"))?;
                    ui.raw().button(
                        key.sub(3 + u32::from(index)),
                        theme
                            .button(ButtonVariant::Secondary)
                            .text(text)
                            .width(Length::Content),
                    )?;
                }
                Ok(())
            },
        )
    }

    /// Mount at the scene root so the overlay remains independent of a scrolling field.
    pub fn overlay(
        &self,
        root: &mut Children<'_, '_>,
        theme: Theme,
        labels: &DateFieldLabels<'_>,
    ) -> Result<(), BuildError> {
        self.overlay_with_day_fields(root, theme, labels, |_, _| Ok(()))
    }

    /// Attach declarations to the calendar and month heading when their day page is mounted.
    pub fn overlay_with_day_fields(
        &self,
        root: &mut Children<'_, '_>,
        theme: Theme,
        labels: &DateFieldLabels<'_>,
        mut attach: impl FnMut(&mut Children<'_, '_>, Key) -> Result<(), BuildError>,
    ) -> Result<(), BuildError> {
        if !root.optional(self.open) {
            return Ok(());
        }
        let screen = root.viewport_size();
        let padding = u32::from(theme.spacing()).min(screen.height / 16);
        let button_height = u32::from(theme.control_height());
        let calendar_height = screen
            .height
            .saturating_sub(button_height + padding * 2)
            .clamp(52, 220);
        root.overlay(
            self.key.sub(1),
            OverlayPolicy::Modal,
            NodeProps {
                width: Length::Fill(1),
                height: Length::Fill(1),
                overlay_color: theme.overlay,
                overlay_alpha: theme.interaction.modal_scrim_alpha,
                ..NodeProps::new()
            },
            |root| {
                let mut ui = ThemedUi::new(root, theme);
                ui.scroll_y(
                    self.key.sub(2),
                    NodeProps {
                        width: Length::Px(screen.width.min(380)),
                        height: Length::Content,
                        padding: EdgeInsets::all(padding as u16),
                        align_cross: Align::Stretch,
                        bg: Some(theme.surface),
                        ..NodeProps::new()
                    },
                    |ui| {
                        if let Some(key) = self.period_key
                            && ui
                                .raw()
                                .variant(self.period != Period::Days, &[true, false])
                        {
                            self.choose_period(ui, key, theme)?;
                        } else {
                            calendar(
                                ui.raw(),
                                self.calendar_key(),
                                self.calendar,
                                Length::Fill(1),
                                calendar_height as u16,
                                theme,
                            )?;
                            attach(ui.raw(), self.calendar_key())?;
                        }
                        ui.wrap(
                            self.key.sub(4),
                            NodeProps::new()
                                .width(Length::Fill(1))
                                .height(Length::Content),
                            |ui| {
                                for (idx, text) in [
                                    labels.previous_year,
                                    labels.next_year,
                                    labels.cancel,
                                    labels.confirm,
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    if self.period != Period::Days && idx != 2 {
                                        continue;
                                    }
                                    let label = ui.raw().text_dyn(text)?;
                                    ui.raw().button(
                                        self.key.sub(5 + idx as u32),
                                        theme
                                            .button(if idx == 3 {
                                                ButtonVariant::Primary
                                            } else {
                                                ButtonVariant::Secondary
                                            })
                                            .text(label)
                                            .width(Length::Content),
                                    )?;
                                }
                                if let Some(key) = self.period_key
                                    && self.period == Period::Days
                                {
                                    let text = ui.raw().text_fmt(format_args!(
                                        "{:04}-{:02}",
                                        self.calendar.view_year, self.calendar.view_month
                                    ))?;
                                    ui.raw().button(
                                        key,
                                        theme
                                            .button(ButtonVariant::Secondary)
                                            .text(text)
                                            .width(Length::Content),
                                    )?;
                                    attach(ui.raw(), key)?;
                                }
                                Ok(())
                            },
                        )
                    },
                )
            },
        )
    }

    pub fn paint(
        &self,
        props: &StoredProps,
        canvas: &mut WidgetCanvas<'_>,
    ) -> Result<(), BuildError> {
        paint_calendar(self.calendar, props, canvas.state, canvas)
    }
}
