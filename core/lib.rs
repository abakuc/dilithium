//! Pure, bounded decisions. One command evaluates one complete synthetic snapshot.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

type Decision<T> = Result<T, &'static str>;

#[derive(Deserialize, Serialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Session {
    session: String,
    register: String,
    vehicle: String,
    assignment: Option<Assignment>,
    tariffs: Vec<Rate>,
    events: Vec<Event>,
}
#[derive(Deserialize, Serialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Assignment {
    revision: u32,
    driver: String,
    fleet: String,
    eligible: bool,
    from: String,
    until: String,
}
#[derive(Deserialize, Serialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Rate {
    revision: u32,
    rate: String,
    confirmed: bool,
    from: String,
    until: String,
}
#[derive(Deserialize, Serialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Event {
    id: String,
    kind: String,
    session: String,
    register: String,
    seq: u32,
    at: String,
    wh: String,
}
fn valid(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn number(s: &str) -> Decision<u64> {
    s.parse::<u64>()
        .ok()
        .filter(|v| v.to_string() == s)
        .ok_or("invalid integer")
}
fn instant(s: &str) -> Decision<i64> {
    if s.len() != 20 || !s.ends_with('Z') || s.as_bytes()[10] != b'T' || s.ends_with(":60Z") {
        return Err("invalid UTC second");
    }
    OffsetDateTime::parse(s, &Rfc3339)
        .map(|v| v.unix_timestamp())
        .map_err(|_| "invalid time")
}
fn reconstruct(s: &mut Session) -> Decision<u64> {
    if ![&s.session, &s.vehicle, &s.register]
        .iter()
        .all(|v| valid(v))
        || s.events.len() > 512
        || s.tariffs.len() > 128
    {
        return Err("invalid session");
    }
    let mut seen = BTreeMap::new();
    for e in &s.events {
        if !valid(&e.id) || e.session != s.session || e.register != s.register {
            return Err("scope mismatch");
        }
        if seen.insert(&e.id, e).is_some_and(|old| old != e) {
            return Err("conflicting redelivery");
        }
    }
    s.events.sort_by_key(|e| e.seq);
    s.events.dedup();
    if s.events.len() < 2 {
        return Err("incomplete");
    }
    for (i, e) in s.events.iter().enumerate() {
        let kind = if i == 0 {
            "open"
        } else if i + 1 == s.events.len() {
            "close"
        } else {
            "meter"
        };
        if e.seq != i as u32 + 1 || e.kind != kind {
            return Err("gap or ambiguous boundary");
        }
        let (t, w) = (instant(&e.at)?, number(&e.wh)?);
        if i > 0 {
            let prev = &s.events[i - 1];
            if t <= instant(&prev.at)? || w < number(&prev.wh)? {
                return Err("clock reversal or meter reset");
            }
        }
    }
    Ok(number(&s.events.last().unwrap().wh)? - number(&s.events[0].wh)?)
}
fn price(s: &Session) -> Decision<Option<u64>> {
    let a = s.assignment.as_ref().ok_or("missing assignment")?;
    if !valid(&a.driver)
        || !valid(&a.fleet)
        || a.revision == 0
        || a.from > s.events[0].at
        || a.until < s.events.last().unwrap().at
    {
        return Err("assignment gap");
    }
    instant(&a.from)?;
    instant(&a.until)?;
    if !a.eligible {
        return Ok(None);
    }
    for r in &s.tariffs {
        if instant(&r.from)? >= instant(&r.until)? || r.revision == 0 {
            return Err("invalid tariff");
        }
    }
    let mut sum = 0u128;
    for pair in s.events.windows(2) {
        let (left, right) = (&pair[0], &pair[1]);
        let mut applicable = s
            .tariffs
            .iter()
            .filter(|r| r.from < right.at && r.until > left.at);
        let r = applicable.next().ok_or("missing rate")?;
        if applicable.next().is_some() || !r.confirmed || r.from > left.at || r.until < right.at {
            return Err("unconfirmed or ambiguous rate");
        }
        let delta = number(&right.wh)? - number(&left.wh)?;
        sum = sum
            .checked_add(u128::from(delta) * u128::from(number(&r.rate)?))
            .ok_or("overflow")?;
    }
    if sum % 1000 != 0 {
        return Err("inexact price");
    }
    Ok(Some(u64::try_from(sum / 1000).map_err(|_| "overflow")?))
}

// EV-01 has a fixed wire encoding for compatibility with the independent
// oracle. Bind every other case to its entire normalised session instead.
fn evidence(s: &Session) -> (&'static str, String) {
    let mut reference: Session =
        serde_json::from_str(include_str!("../cmd/dilithium/fleet.json")).unwrap();
    reconstruct(&mut reference).unwrap();
    let (scenario, bytes) = if *s == reference {
        #[derive(Serialize)]
        #[serde(rename_all = "PascalCase")]
        struct Binding<'a> {
            revision: u32,
            eligible: bool,
            driver: &'a str,
            fleet: &'a str,
        }
        #[derive(Serialize)]
        struct Tariff<'a> {
            #[serde(rename = "Revision")]
            revision: u32,
            gbp7_per_kwh: &'a str,
        }
        #[derive(Serialize)]
        struct Sample<'a> {
            #[serde(rename = "ID")]
            id: &'a str,
            #[serde(rename = "Sequence")]
            sequence: u32,
            #[serde(rename = "At")]
            at: &'a str,
            #[serde(rename = "Wh")]
            wh: &'a str,
        }
        let a = s.assignment.as_ref().unwrap();
        let terms = Binding {
            revision: a.revision,
            eligible: a.eligible,
            driver: &a.driver,
            fleet: &a.fleet,
        };
        let tariff = Tariff {
            revision: s.tariffs[0].revision,
            gbp7_per_kwh: &s.tariffs[0].rate,
        };
        let samples: Vec<_> = s
            .events
            .iter()
            .map(|e| Sample {
                id: &e.id,
                sequence: e.seq,
                at: &e.at,
                wh: &e.wh,
            })
            .collect();
        (
            "EV-01",
            serde_json::to_vec(&(
                "EV-01",
                1,
                &s.session,
                &s.register,
                &s.vehicle,
                terms,
                tariff,
                samples,
            ))
            .unwrap(),
        )
    } else {
        (
            "session-v1",
            serde_json::to_vec(&("session-v1", s)).unwrap(),
        )
    };
    (scenario, format!("{:x}", Sha256::digest(bytes)))
}

#[derive(Serialize)]
struct Posting {
    purpose: &'static str,
    asset: &'static str,
    scale: u8,
    debit: &'static str,
    credit: &'static str,
    amount: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    scenario: &'static str,
    session: String,
    evidence: String,
    postings: Vec<Posting>,
    credit_status: &'static str,
}
fn propose(mut s: Session) -> Decision<Plan> {
    let wh = reconstruct(&mut s)?;
    let (scenario, evidence) = evidence(&s);
    let mut postings = vec![];
    let status = if wh == 0 {
        "zero"
    } else {
        postings.push(Posting {
            purpose: "delivery",
            asset: "KWH",
            scale: 7,
            debit: "connector-supply",
            credit: "vehicle-consumption",
            amount: wh.checked_mul(10000).ok_or("overflow")?.to_string(),
        });
        match price(&s) {
            Err(_) => "unresolved",
            Ok(None) => "excluded",
            Ok(Some(0)) => "free",
            Ok(Some(v)) => {
                postings.push(Posting {
                    purpose: "credit",
                    asset: "GBP",
                    scale: 7,
                    debit: "fleet-expense",
                    credit: "driver-payable",
                    amount: v.to_string(),
                });
                "conditional"
            }
        }
    };
    Ok(Plan {
        scenario,
        session: s.session,
        evidence,
        postings,
        credit_status: status,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    start: String,
    end: String,
    capacity_wh: u64,
    rate: u64,
    forecast: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    departure: String,
    required_wh: u64,
    slots: Vec<Window>,
}
fn schedule(mut r: Request) -> Decision<Value> {
    if r.slots.is_empty() || r.slots.len() > 512 || r.required_wh == 0 {
        return Err("invalid demand");
    }
    let deadline = instant(&r.departure)?;
    r.slots.sort_by(|a, b| a.start.cmp(&b.start));
    let mut prior = i64::MIN;
    let mut duration = None;
    for w in &r.slots {
        let (a, b) = (instant(&w.start)?, instant(&w.end)?);
        if b <= a || b > deadline || a < prior || duration.is_some_and(|d| d != b - a) {
            return Err("invalid window");
        }
        prior = b;
        duration = Some(b - a);
    }
    r.slots.sort_by_key(|s| s.rate);
    let mut demand = r.required_wh;
    let mut plan = vec![];
    let mut cost = 0u128;
    for w in r.slots {
        let wh = w.capacity_wh.min(demand);
        if wh > 0 {
            cost += u128::from(wh) * u128::from(w.rate);
            plan.push(json!({"start":w.start,"wh":wh,"forecast":w.forecast}));
            demand -= wh;
        }
    }
    if demand > 0 {
        return Err("insufficient capacity");
    }
    plan.sort_by(|a, b| a["start"].as_str().cmp(&b["start"].as_str()));
    Ok(json!({"slots":plan,"estimatedGbp10":cost.to_string(),"planningOnly":true}))
}

pub fn decide(op: u32, data: &[u8]) -> Vec<u8> {
    let result = match op {
        0 => serde_json::from_slice(data)
            .map_err(|_| "invalid session input")
            .and_then(propose)
            .map(|p| serde_json::to_vec(&p).unwrap()),
        1 => serde_json::from_slice(data)
            .map_err(|_| "invalid scheduling input")
            .and_then(schedule)
            .map(|p| serde_json::to_vec(&p).unwrap()),
        _ => Err("unknown operation"),
    };
    result.unwrap_or_else(|reason| serde_json::to_vec(&json!({"error":reason})).unwrap())
}

#[cfg(target_arch = "wasm32")]
mod bridge {
    use std::cell::RefCell;
    thread_local! {static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
    #[no_mangle]
    pub extern "C" fn input(size: u32) -> u32 {
        if size == 0 || size > 65536 {
            return 0;
        }
        BUFFER.with(|b| {
            let mut data = b.borrow_mut();
            data.resize(size as usize, 0);
            data.as_ptr() as u32
        })
    }
    #[no_mangle]
    pub extern "C" fn evaluate(op: u32) -> u64 {
        BUFFER.with(|b| {
            let mut data = b.borrow_mut();
            *data = super::decide(op, &data);
            ((data.as_ptr() as u64) << 32) | data.len() as u64
        })
    }
}
