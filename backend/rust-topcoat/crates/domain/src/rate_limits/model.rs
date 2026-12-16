use std::{collections::BTreeMap, net::IpAddr, str::FromStr};

use app_core::{
    error::AppError,
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

/// What calls are counted for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallerKind {
    #[default]
    Address,
    Install,
    User,
}

impl CallerKind {
    pub const ALL: [Self; 3] = [Self::Address, Self::Install, Self::User];

    /// Stored: never rename one.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Install => "install",
            Self::User => "user",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Address => "IP address",
            Self::Install => "Install",
            Self::User => "User",
        }
    }
}

impl FromStr for CallerKind {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == value)
            .ok_or_else(|| AppError::field("kind", "Unknown kind of caller."))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Caller {
    pub kind: CallerKind,
    pub id: String,
}

impl Caller {
    /// One IPv6 customer gets at least a /64 network and can use any address
    /// in it, so the network is counted.
    #[must_use]
    pub fn address(ip: IpAddr) -> Self {
        let id = match ip.to_canonical() {
            IpAddr::V4(ip) => ip.to_string(),
            IpAddr::V6(ip) => {
                let network = u128::from(ip) & !u128::from(u64::MAX);
                format!("{}/64", std::net::Ipv6Addr::from(network))
            }
        };
        Self {
            kind: CallerKind::Address,
            id,
        }
    }

    #[must_use]
    pub fn install(id: Uuid) -> Self {
        Self {
            kind: CallerKind::Install,
            id: id.to_string(),
        }
    }

    #[must_use]
    pub fn user(id: Uuid) -> Self {
        Self {
            kind: CallerKind::User,
            id: id.to_string(),
        }
    }

    /// An address nobody on the internet has. A client with one is a proxy
    /// in front of this server that is missing in `TRUSTED_PROXIES`, and
    /// limiting it would lock out every user at once.
    #[must_use]
    pub fn is_private_address(&self) -> bool {
        if self.kind != CallerKind::Address {
            return false;
        }
        match self.id.trim_end_matches("/64").parse() {
            Ok(IpAddr::V4(ip)) => {
                let [a, b, ..] = ip.octets();
                let shared = a == 100 && (64..128).contains(&b);
                ip.is_private() || ip.is_loopback() || ip.is_link_local() || shared
            }
            // `::1` is stored as its network, `::`.
            Ok(IpAddr::V6(ip)) => {
                ip.is_unspecified() || ip.is_unique_local() || ip.is_unicast_link_local()
            }
            Err(_) => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallTally {
    /// All of them, the refused ones too.
    pub calls: u64,
    pub blocked: u64,
}

impl CallTally {
    pub fn add(&mut self, other: Self) {
        self.calls += other.calls;
        self.blocked += other.blocked;
    }
}

/// How often one caller was refused at one route in one hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockedTimes {
    pub times: u64,
    pub last_at: DateTime<Utc>,
}

/// What was counted since it was last saved, per hour. Sorted, so servers
/// that save at the same time lock the rows in the same order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallCounts {
    pub traffic: BTreeMap<DateTime<Utc>, CallTally>,
    pub callers: BTreeMap<(DateTime<Utc>, Caller), CallTally>,
    /// The text is the route: `POST /api/v1/devices`.
    pub blocked: BTreeMap<(DateTime<Utc>, Caller, String), BlockedTimes>,
}

impl CallCounts {
    /// More than this are never kept, whatever an attacker sends.
    const MAX_ROWS: usize = 100_000;

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.traffic.is_empty() && self.callers.is_empty() && self.blocked.is_empty()
    }

    pub fn add_caller(&mut self, hour: DateTime<Utc>, caller: &Caller, tally: CallTally) {
        let key = (hour, caller.clone());
        if let Some(sum) = self.callers.get_mut(&key) {
            sum.add(tally);
        } else if self.callers.len() < Self::MAX_ROWS {
            self.callers.insert(key, tally);
        }
    }

    pub fn add_blocked(
        &mut self,
        hour: DateTime<Utc>,
        caller: &Caller,
        route: &str,
        more: BlockedTimes,
    ) {
        let key = (hour, caller.clone(), route.to_owned());
        if let Some(sum) = self.blocked.get_mut(&key) {
            sum.times += more.times;
            sum.last_at = sum.last_at.max(more.last_at);
        } else if self.blocked.len() < Self::MAX_ROWS {
            self.blocked.insert(key, more);
        }
    }

    pub fn merge(&mut self, other: Self) {
        for (hour, tally) in other.traffic {
            self.traffic.entry(hour).or_default().add(tally);
        }
        for ((hour, caller), tally) in other.callers {
            self.add_caller(hour, &caller, tally);
        }
        for ((hour, caller, route), times) in other.blocked {
            self.add_blocked(hour, &caller, &route, times);
        }
    }
}

/// A row of the list of refused calls: one caller and route in one hour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedCall {
    pub id: Uuid,
    pub caller: Caller,
    pub route: String,
    pub times: u64,
    pub last_at: DateTime<Utc>,
}

impl Keyed for BlockedCall {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.last_at,
            id: self.id,
        }
    }
}

/// The numbers of the admin page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub total: CallTally,
    /// Every day of the period, oldest first.
    pub days: Vec<(NaiveDate, CallTally)>,
    /// The busiest callers of one kind, most calls first.
    pub callers: Vec<(Caller, CallTally)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(text: &str) -> Caller {
        Caller::address(text.parse().unwrap())
    }

    #[test]
    fn an_ipv6_network_is_one_caller() {
        assert_eq!(address("2001:db8:1:2::1"), address("2001:db8:1:2:ffff::9"));
        assert_ne!(address("2001:db8:1:2::1"), address("2001:db8:1:3::1"));
        assert_eq!(address("2001:db8:1:2::1").id, "2001:db8:1:2::/64");
        assert_eq!(address("::ffff:203.0.113.7").id, "203.0.113.7");
    }

    #[test]
    fn private_addresses_are_known() {
        for private in [
            "127.0.0.1",
            "10.1.2.3",
            "172.18.0.1",
            "192.168.1.4",
            "100.64.0.1",
            "::1",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(address(private).is_private_address(), "{private}");
        }
        for public in ["203.0.113.7", "172.32.0.1", "100.128.0.1", "2001:db8::1"] {
            assert!(!address(public).is_private_address(), "{public}");
        }
        assert!(!Caller::user(Uuid::nil()).is_private_address());
    }
}
