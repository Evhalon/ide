//! Dates and times as the user reads them.

use time::{OffsetDateTime, UtcOffset};
use time_format::{TimestampFormat, format_date, format_local_timestamp, format_time};

#[derive(Clone, Copy)]
pub struct Clock {
    offset: UtcOffset,
}

impl Clock {
    pub fn local() -> Self {
        Self {
            offset: UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC),
        }
    }

    fn read(&self, time_ms: i64) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(time_ms / 1000)
            .unwrap_or(OffsetDateTime::UNIX_EPOCH)
            .to_offset(self.offset)
    }

    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc().to_offset(self.offset)
    }

    pub fn day(&self, time_ms: i64) -> String {
        format_date(self.read(time_ms), self.now(), true)
    }

    pub fn time(&self, time_ms: i64) -> String {
        format_time(self.read(time_ms))
    }

    pub fn relative(&self, time_ms: i64) -> String {
        format_local_timestamp(self.read(time_ms), self.now(), TimestampFormat::Relative)
    }
}
