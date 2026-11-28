//! Local time for notifications: Mac timezone + Region date/time format (L3 §11).

use ai4wardman_application::ports::Clock;

#[derive(Default)]
pub struct SystemClock;

#[cfg(target_os = "macos")]
impl Clock for SystemClock {
    fn now_display(&self) -> String {
        use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle};
        // NSDateFormatter uses the user's current locale and Region settings.
        let formatter = NSDateFormatter::new();
        formatter.setDateStyle(NSDateFormatterStyle::MediumStyle);
        formatter.setTimeStyle(NSDateFormatterStyle::MediumStyle);
        formatter.stringFromDate(&NSDate::now()).to_string()
    }
}

#[cfg(not(target_os = "macos"))]
impl Clock for SystemClock {
    fn now_display(&self) -> String {
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_current_time() {
        assert!(!SystemClock.now_display().trim().is_empty());
    }
}
