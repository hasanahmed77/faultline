//! Writes a run down so briefly that it fits in a web address, and reads it back.
//!
//! `48213.1534000s100.2088000c3.3940000.9e601cc1ccf76cea` means: seed 48213; save 100 after 1,534,000 µs; crash
//! server 3 after 2,088,000 µs; the run got to 3,940,000 µs, and had this fingerprint then.
//!
//! Anyone can write a link, so reading one must never panic or keep the page busy for long.

use std::time::Duration;

/// Something that the visitor did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Save(String),
    Read,
    Crash(u32),
    Restart(u32),
    CutOff(u32),
    Reconnect(u32),
}

/// Everything it takes to repeat a run, and to check that it went the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub seed: u32,
    pub actions: Vec<(Duration, Action)>,
    pub end: Duration,
    pub fingerprint: String,
}

/// Longer runs would take noticeable time to repeat, and don't fit in an address that people can send.
const MAX_LENGTH: Duration = Duration::from_secs(3600);
const MAX_ACTIONS: usize = 300;

/// Balances are whole numbers of up to 6 digits.
fn is_balance(text: &str) -> bool {
    (1..=6).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Returns nothing if [`read`] wouldn't accept the link.
pub fn write(recipe: &Recipe) -> Option<String> {
    let Recipe {
        seed,
        actions,
        end,
        fingerprint,
    } = recipe;
    if *end > MAX_LENGTH || actions.len() > MAX_ACTIONS {
        return None;
    }
    let mut link = seed.to_string();
    for (time, action) in actions {
        let action = match action {
            Action::Save(balance) if is_balance(balance) => format!("s{balance}"),
            Action::Save(_) => return None,
            Action::Read => "r".to_string(),
            Action::Crash(server) => format!("c{server}"),
            Action::Restart(server) => format!("u{server}"),
            Action::CutOff(server) => format!("x{server}"),
            Action::Reconnect(server) => format!("o{server}"),
        };
        link += &format!(".{}{action}", time.as_micros());
    }
    Some(link + &format!(".{}.{fingerprint}", end.as_micros()))
}

/// Returns nothing if this isn't a link that [`write`] could have made for a cluster of this size.
pub fn read(link: &str, servers: u32) -> Option<Recipe> {
    let mut parts = link.split('.');
    let seed = parts.next()?.parse().ok()?;
    let fingerprint = parts.next_back()?.to_string();
    let end = Duration::from_micros(parts.next_back()?.parse().ok()?);
    // One more than allowed is enough to notice that there are too many.
    let actions = parts
        .take(MAX_ACTIONS + 1)
        .map(|part| read_action(part, servers))
        .collect::<Option<Vec<_>>>()?;

    let in_order = actions.is_sorted_by_key(|(time, _)| *time);
    let in_time = actions.last().is_none_or(|(time, _)| *time <= end) && end <= MAX_LENGTH;
    (in_order && in_time && actions.len() <= MAX_ACTIONS).then_some(Recipe {
        seed,
        actions,
        end,
        fingerprint,
    })
}

fn read_action(part: &str, servers: u32) -> Option<(Duration, Action)> {
    let (time, action) = part.split_at(part.find(|c: char| !c.is_ascii_digit())?);
    let time = Duration::from_micros(time.parse().ok()?);
    let mut rest = action.chars();
    let letter = rest.next()?;
    let argument = rest.as_str();
    if letter == 's' {
        return is_balance(argument).then(|| (time, Action::Save(argument.to_string())));
    }
    if letter == 'r' {
        return argument.is_empty().then_some((time, Action::Read));
    }
    let server = argument.parse().ok().filter(|server| *server < servers)?;
    let action = match letter {
        'c' => Action::Crash(server),
        'u' => Action::Restart(server),
        'x' => Action::CutOff(server),
        'o' => Action::Reconnect(server),
        _ => return None,
    };
    Some((time, action))
}
