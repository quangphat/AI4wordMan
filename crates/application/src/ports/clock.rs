/// Local wall-clock formatting for notifications (Mac local timezone and
/// Region/Date & Time format, L3 §11).
pub trait Clock: Send + Sync {
    fn now_display(&self) -> String;
}
