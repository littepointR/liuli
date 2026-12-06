//! These property names are part of the application DSL. A widget can reorder
//! its Rust arguments without breaking declarations in downstream crates.
#![cfg(feature = "output-routing")]

macro_rules! properties {
    ([$($parent:tt)*] [$($position:tt)*] $explicit_key:literal [$($field:ident),*] [$($optional:ident),*] [$($text:ident),*]) => {
        [$(match stringify!($field) { "t" => "theme", field => field }),*]
    };
}

macro_rules! check {
    ($($name:ident ($($property:ident),*);)*) => {$({
        let mut actual = liuli_widgets::dsl::$name!([properties]);
        let mut expected = [$(stringify!($property)),*];
        actual.sort_unstable();
        expected.sort_unstable();
        assert_eq!(actual.as_slice(), expected.as_slice(), "{}", stringify!($name));
    })*};
}

#[test]
fn public_widget_properties() {
    check! {
        VirtualList(keys, count, row_height, offset, viewport, policy, row);
        VirtualListFill(keys, count, row_height, state, policy, row);
        DataTable(base_key, cols, rows, selected_row, row_height, theme);
        Tabs(key, items, selected, layout, theme);
        Checkbox(key, label, checked, enabled, theme);
        Radio(key, label, selected, theme);
        Dropdown(keys, item_base_key, options, state, presence, theme);
        Roller(key, width, height, state, theme);
        MultiLineEditor(key, width, height, state, theme);
        Selector(key, items, selected, theme);
        NumberEditor(key, range, value, step, theme);
        SpinBox(key, state, width, theme);
        PinInput(key, state, width, height, theme);
        Ipv4Input(key, state, width, theme);
        HexInput(key, state, width, theme);
        RangeSlider(key, state, width, theme);
        ColorTempSlider(key, kelvin, min_k, max_k, theme);
        Meter(key, range, value, theme);
        TickedSlider(key, range, value, step, ticks, theme);
        BadgeButton(keys, label, badge_text, badge_bg, theme);
        Gauge(key, value, range, dial, diameter, ticks, label, theme, parts, transitions);
        Spinner(key, diameter, now, theme);
        RichText(key, width, height, input, theme);
        MarqueeLabel(key, props, marquee);
        QrCode(key, qr, side_px, theme);
        Calendar(key, state, width, height, theme);
        DatePicker(key, state, width, height, theme);
        TimePicker(key, state, width, height, theme);
        DurationPicker(key, state, width, height, theme);
        WeekdayRepeat(key, state, width, theme);
        TextBox(key, editor, placeholder, active, theme);
        SoftKeyboard(key, state, height, fonts, theme);
        SoftKeyboardNodes(base_key, state, dict, height, theme);
        FormRow(base_key, title, icon, subtitle, error, value_text, compact, compact_below, theme, trailing);
        AccordionHeader(key, title, summary, expanded, theme);
        TreeRow(key, label, depth, has_children, expanded, selected, is_last_sibling, icon, theme);
        WizardSteps(key, steps, current, height, theme);
        WizardStepsRow(base_key, steps, current, error_mask, theme);
        Banner(base_key, kind, message, action_label, theme);
        EmptyState(base_key, icon, title, subtitle, action_label, theme);
        SoftkeyBar(base_key, labels, active_idx, theme);
        Dialog(keys, confirm, title, body, cancel, destructive, cancel_first, presence, theme);
        Toast(key, text, theme);
        Card(key, surface, content);
        SurfaceColumn(key, surface, base, content);
        ThemeScope(style, content);
        EffectsScope(effects, content);
        ToggleRow(row_key, label_key, toggle_key, label, checked);
        DateField(controller);
        DateFieldOverlay(controller, theme, labels, day_fields);
        SelectableTable(table, values, cols, rows, row_height, theme);
        TabsPanel(key, tabs, model, props, theme);
        TabbedPages(keys, tabs, model, theme);
    }
    #[cfg(feature = "widget-behaviors")]
    check! { SliderReadout(key, range, step, reading, fonts); }
    #[cfg(feature = "interactive-overlays")]
    check! {
        NavigationDrawer(controller, keys, items, viewport_width, theme, content);
        BottomSheet(controller, keys, theme, content);
        RefreshIndicator(controller, key, label_key, idle_text, refreshing_text, theme);
        CollapsingHeader(controller, key, props, content);
        SwipeDismiss(controller, key, props, content);
        OverscrollGlow(controller, key, width, height, theme);
        AnchoredPopover(portal_key, anchor, max_width, policy, theme, content);
        VariableVirtualList(keys, count, cache, offset, viewport, policy, row);
        VariableVirtualListFill(keys, count, cache, state, policy, row);
    }
    #[cfg(feature = "menu")]
    check! { Menu(menu, state, theme); }
}
