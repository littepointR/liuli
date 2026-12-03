use liuli::prelude::*;
use liuli_lvgl_widgets::{Locale, Model, Presentation, WidgetsApp, fonts};
use liuli_sim::{
    session::AppSession,
    window::{DesktopWindow, WindowConfig},
};

fn run<F: FontProvider + liuli::core::layout::TextMeasurer>(
    model: Model,
    fonts: F,
    size: Size,
) -> Result<(), String> {
    let mut storage = Box::new(Storage::new());
    let mut session =
        AppSession::<WidgetsApp, F>::new(&mut storage, model, fonts, size, InstantMs(0), true)?;
    DesktopWindow::run_app(
        &mut session,
        WindowConfig::new("Liuli | LVGL Widgets").with_hud(false),
    )
}
fn main() -> Result<(), String> {
    let mut size = Size::new(800, 480);
    let mut options = Presentation::default();
    let mut slideshow = false;
    let mut args = std::env::args().skip(1);
    while let Some(option) = args.next() {
        match option.as_str() {
            "--slideshow" => slideshow = true,
            "--size" => {
                let arg = args.next().ok_or("expected WIDTHxHEIGHT")?;
                let (w, h) = arg.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
                let axis = |s: &str| {
                    s.parse::<u16>()
                        .ok()
                        .filter(|&n| n > 0)
                        .map(u32::from)
                        .ok_or("invalid framebuffer size")
                };
                size = Size::new(axis(w)?, axis(h)?);
            }
            "--theme" => {
                options.dark = match args.next().as_deref() {
                    Some("dark") => true,
                    Some("light") => false,
                    _ => return Err("expected --theme light|dark".into()),
                }
            }
            "--locale" => {
                options.locale = match args.next().as_deref() {
                    Some("en") => Locale::English,
                    #[cfg(feature = "international")]
                    Some("zh") => Locale::Chinese,
                    #[cfg(feature = "international")]
                    Some("ar") => Locale::Arabic,
                    #[cfg(feature = "international")]
                    Some("en-long") => Locale::LongEnglish,
                    _ => {
                        return Err(
                            "use --locale en, or enable international for zh|ar|en-long".into()
                        );
                    }
                }
            }
            "--large-text" if cfg!(feature = "international") => options.large_text = true,
            _ => {
                return Err(format!(
                    "unsupported option {option} (use --size, --locale, --theme, --large-text or --slideshow)"
                ));
            }
        }
    }
    let mut model = Model::with_presentation(size, options);
    if slideshow {
        model.start_slideshow(InstantMs(0));
    }
    #[cfg(feature = "international")]
    if options.uses_shaping() {
        return run(model, options.shaped_fonts(), size);
    }
    run(model, fonts(), size)
}
