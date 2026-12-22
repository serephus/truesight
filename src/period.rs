use redb::{Key, TypeName, Value};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RatingPeriod {
    Day,
    Week,
    Month,
}

impl RatingPeriod {
    pub const ALL: [RatingPeriod; 3] = [RatingPeriod::Day, RatingPeriod::Week, RatingPeriod::Month];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    pub fn seconds(self) -> u32 {
        match self {
            Self::Day => 86_400,
            Self::Week => 604_800,
            Self::Month => 2_592_000,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "day" => Some(Self::Day),
            "week" => Some(Self::Week),
            "month" => Some(Self::Month),
            _ => None,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Day => 1,
            Self::Week => 2,
            Self::Month => 3,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Day,
            2 => Self::Week,
            3 => Self::Month,
            other => panic!("invalid rating period code {other}"),
        }
    }
}

impl Value for RatingPeriod {
    type SelfType<'a>
        = RatingPeriod
    where
        Self: 'a;
    type AsBytes<'a>
        = [u8; 1]
    where
        Self: 'a;

    fn fixed_width() -> Option<usize> {
        Some(1)
    }

    fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
    where
        Self: 'a,
    {
        Self::from_code(data[0])
    }

    fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
    where
        Self: 'b,
    {
        [value.code()]
    }

    fn type_name() -> TypeName {
        TypeName::new("truesight::RatingPeriod")
    }
}

impl Key for RatingPeriod {
    fn compare(data1: &[u8], data2: &[u8]) -> Ordering {
        Self::from_bytes(data1).cmp(&Self::from_bytes(data2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for period in RatingPeriod::ALL {
            assert_eq!(RatingPeriod::parse(period.as_str()), Some(period));
        }
        assert_eq!(RatingPeriod::parse("year"), None);
    }
}
