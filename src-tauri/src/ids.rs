use std::{fmt, str::FromStr, time::Duration};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// Time supplied to reducers by the caller. `mono` never goes back, `unix_ms` can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub mono: Duration,
    pub unix_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotCanonical;

impl fmt::Display for NotCanonical {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a canonical decimal")
    }
}

macro_rules! decimal_string {
    ($(#[$doc:meta])* $name:ident($inner:ty)) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub $inner);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = NotCanonical;

            fn from_str(text: &str) -> Result<Self, NotCanonical> {
                let value: $inner = text.parse().map_err(|_| NotCanonical)?;
                (value.to_string() == text)
                    .then_some(Self(value))
                    .ok_or(NotCanonical)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer)?
                    .parse()
                    .map_err(de::Error::custom)
            }
        }
    };
}

decimal_string!(
    /// Row keys and generations.
    Id(u64)
);
decimal_string!(
    /// Two unsigned 32-bit numbers of the game joined as decimal text. That exceeds 64 bits.
    PlayerId(u128)
);
decimal_string!(
    /// Unix milliseconds.
    Millis(i64)
);

/// `None` if the trimmed text cannot be the name of a player.
pub fn player_name(text: &str) -> Option<String> {
    let name = text.trim();
    ((1..=64).contains(&name.encode_utf16().count()) && !name.contains(char::is_control))
        .then(|| name.to_owned())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
#[repr(u8)]
pub enum Channel {
    Local,
    Global,
    Alert,
    Trade,
    Party,
    Clan,
    Event,
    Server,
    Dm,
}

impl Channel {
    pub const ALL: [Self; 9] = [
        Self::Local,
        Self::Global,
        Self::Alert,
        Self::Trade,
        Self::Party,
        Self::Clan,
        Self::Event,
        Self::Server,
        Self::Dm,
    ];

    /// Unicode scalar values of an outgoing message.
    pub const fn limit(self) -> usize {
        match self {
            Self::Global | Self::Trade | Self::Event => 300,
            Self::Local | Self::Party | Self::Server => 500,
            Self::Alert | Self::Clan | Self::Dm => 1000,
        }
    }

    /// Whether sending needs a match from the server bridge.
    pub const fn needs_game_context(self) -> bool {
        matches!(self, Self::Local | Self::Party | Self::Server)
    }
}

impl From<Channel> for u8 {
    fn from(channel: Channel) -> Self {
        channel as Self
    }
}

impl TryFrom<u8> for Channel {
    type Error = String;

    fn try_from(id: u8) -> Result<Self, String> {
        Self::ALL
            .get(usize::from(id))
            .copied()
            .ok_or_else(|| "unknown channel".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_must_be_canonical() {
        let longest = PlayerId(42_949_672_954_294_967_295);
        assert_eq!("42949672954294967295".parse(), Ok(longest));
        for alias in ["", "+7", "-7", "07", " 7", "-0", "7.0"] {
            assert_eq!(alias.parse::<PlayerId>(), Err(NotCanonical), "{alias}");
        }
        assert!(serde_json::from_str::<Id>("7").is_err());
    }

    #[test]
    fn channels_match_their_wire_number() {
        for (id, channel) in (0u8..).zip(Channel::ALL) {
            assert_eq!(u8::from(channel), id);
            assert_eq!(Channel::try_from(id), Ok(channel));
        }
        assert!(Channel::try_from(9).is_err());
    }
}
