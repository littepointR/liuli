//! A GT911 interrupt resumes periodic sampling, including during a blocking frame.
unsafe extern "C" {
    fn fk_touch_irq_init();
    fn fk_touch_irq_ack();
}
pub fn enable() {
    unsafe { fk_touch_irq_init() };
}
#[unsafe(no_mangle)]
extern "C" fn EXTI3() {
    unsafe { fk_touch_irq_ack() };
    #[cfg(not(feature = "frame-replay"))]
    crate::sampling::kick();
}
