use std::str::FromStr;

use miette::miette;
use regex::Regex;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};

mod merge_with;
pub use merge_with::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Percent(pub f64);

// MIN and MAX generics are only used during parsing to check the value.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct FloatOrInt<const MIN: i32, const MAX: i32>(pub f64);

/// Flag, with an optional explicit value.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(transparent)]
pub struct Flag(pub bool);

/// `Regex` that implements `PartialEq` by its string form.
#[derive(Debug, Clone)]
pub struct RegexEq(pub Regex);

impl PartialEq for RegexEq {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_str() == other.0.as_str()
    }
}

impl Eq for RegexEq {}

impl FromStr for RegexEq {
    type Err = <Regex as FromStr>::Err;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Regex::from_str(s).map(Self)
    }
}

impl FromStr for Percent {
    type Err = miette::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((value, empty)) = s.split_once('%') else {
            return Err(miette!("value must end with '%'"));
        };

        if !empty.is_empty() {
            return Err(miette!("trailing characters after '%' are not allowed"));
        }

        let value: f64 = value.parse().map_err(|_| miette!("error parsing value"))?;
        Ok(Percent(value / 100.))
    }
}

impl<const MIN: i32, const MAX: i32> MergeWith<FloatOrInt<MIN, MAX>> for f64 {
    fn merge_with(&mut self, part: &FloatOrInt<MIN, MAX>) {
        *self = part.0;
    }
}

impl MergeWith<Flag> for bool {
    fn merge_with(&mut self, part: &Flag) {
        *self = part.0;
    }
}

impl<'de> Deserialize<'de> for Percent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for RegexEq {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(de::Error::custom)
    }
}

impl<'de, const MIN: i32, const MAX: i32> Deserialize<'de> for FloatOrInt<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FloatOrIntVisitor<const MIN: i32, const MAX: i32>;

        impl<const MIN: i32, const MAX: i32> Visitor<'_> for FloatOrIntVisitor<MIN, MAX> {
            type Value = FloatOrInt<MIN, MAX>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "a number between {MIN} and {MAX}")
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                if (i64::from(MIN)..=i64::from(MAX)).contains(&v) {
                    Ok(FloatOrInt(v as f64))
                } else {
                    Err(E::custom(format!("value must be between {MIN} and {MAX}")))
                }
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                let min = u64::try_from(MIN).unwrap_or(0);
                let max = u64::try_from(MAX).unwrap_or(0);
                if MAX >= 0 && (min..=max).contains(&v) {
                    Ok(FloatOrInt(v as f64))
                } else {
                    Err(E::custom(format!("value must be between {MIN} and {MAX}")))
                }
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
                if (f64::from(MIN)..=f64::from(MAX)).contains(&v) {
                    Ok(FloatOrInt(v))
                } else {
                    Err(E::custom(format!("value must be between {MIN} and {MAX}")))
                }
            }
        }

        deserializer.deserialize_any(FloatOrIntVisitor::<MIN, MAX>)
    }
}
