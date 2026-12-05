//! These property names are part of the application DSL. A widget can reorder
//! its Rust arguments without breaking declarations in downstream crates.
#![cfg(feature = "output-routing")]

macro_rules! properties {
    ([$($parent:tt)*] [$($field:ident),*]) => {
        [$(match stringify!($field) { "t" => "theme", field => field }),*]
    };
}

macro_rules! check {
    ($($name:ident ($($property:ident),*);)*) => {$({
        let mut actual = liuli_widgets::$name!([properties]);
        let mut expected = [$(stringify!($property)),*];
        actual.sort_unstable();
        expected.sort_unstable();
        assert_eq!(actual.as_slice(), expected.as_slice(), "{}", stringify!($name));
    })*};
}

#[test]
fn public_widget_properties() {
    check! {
        virtual_list(keys, count, row_height, offset, viewport, row);
        virtual_list_with_policy(keys, count, row_height, offset, viewport, policy, row);
        virtual_list_fill(keys, count, row_height, state, policy, row);
        data_table(base_key, cols, rows, selected_row, row_height, theme);
        tabs(key, items, selected, theme);
        tab_strip(key, items, selected, layout, theme);
        checkbox(key, label, checked, theme);
        radio(key, label, selected, theme);
        dropdown(keys, item_base_key, options, state, theme);
        roller(key, width, height, state, theme);
        multi_line_editor(key, width, height, state, theme);
        selector(key, items, selected, theme);
        number_editor(key, range, value, step, theme);
        spin_box(key, state, width, theme);
        pin_input(key, state, width, theme);
        pin_input_sized(key, state, width, height, theme);
        ipv4_input(key, state, width, theme);
        hex_input(key, state, width, theme);
        range_slider(key, state, width, theme);
        color_temp_slider(key, kelvin, min_k, max_k, theme);
        meter(key, range, value, theme);
        arc_knob(key, diameter, range, value, step, label, theme);
        ticked_slider(key, range, value, step, ticks, theme);
        badge_button(keys, label, badge_text, badge_bg, theme);
        gauge(key, spec, theme);
        spinner(key, diameter, now, theme);
        rich_text(key, width, height, theme);
        rich_text_with_input(key, width, height, input, theme);
        marquee_label(key, props, marquee);
        qr_code(key, qr, side_px, theme);
        calendar(key, state, width, height, theme);
        date_picker(key, state, width, height, theme);
        time_picker(key, state, width, height, theme);
        duration_picker(key, state, width, theme);
        duration_picker_sized(key, state, width, height, theme);
        weekday_repeat(key, state, width, theme);
        text_box(key, editor, placeholder, theme);
        text_box_with_focus(key, editor, placeholder, active, theme);
        soft_keyboard(key, state, height, theme);
        soft_keyboard_measured(key, state, max_height, fonts, theme);
        soft_keyboard_nodes(base_key, state, dict, height, theme);
        form_row(base_key, spec, theme, trailing);
        accordion_header(key, title, summary, expanded, theme);
        tree_row(key, spec, theme);
        wizard_steps(key, steps, current, height, theme);
        wizard_steps_row(base_key, steps, current, error_mask, theme);
        banner(base_key, kind, message, action_label, theme);
        empty_state(base_key, icon, title, subtitle, action_label, theme);
        softkey_bar(base_key, labels, active_idx, theme);
        dialog(keys, spec, theme);
        dialog_with_presence(keys, spec, presence, theme);
        toast(key, text, theme);
    }
    let enabled = liuli_widgets::inputs::checkbox_enabled!([properties]);
    assert_eq!(enabled, ["key", "label", "checked", "enabled", "theme"]);
    #[cfg(feature = "widget-behaviors")]
    check! { slider_readout(key, range, step, reading, fonts); }
    #[cfg(feature = "interactive-overlays")]
    check! {
        anchored_popover(portal_key, anchor, max_width, theme, f);
        anchored_popover_with_policy(portal_key, policy, anchor, max_width, theme, f);
        dropdown_with_presence(keys, item_base_key, options, state, presence, theme);
        variable_virtual_list(keys, count, cache, offset, viewport, policy, row);
        variable_virtual_list_fill(keys, count, cache, state, policy, row);
    }
    #[cfg(feature = "surfaces")]
    check! { apply_modal_backdrop_scale(content_key, open_permille, min_scale_permille); }
}
