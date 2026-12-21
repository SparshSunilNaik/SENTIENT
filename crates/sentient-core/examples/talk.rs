// Print a sample of conversation lines after some days (for reviewing dialogue variety).
use sentient_core::*;
fn main() {
    let mut w = new_world(42, WorldConfig { population: 60, ..Default::default() });
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..(10 * 1440) {
        w.step();
        if let Some(t) = w.talk_feed.back() {
            seen.insert(t.line.split(':').nth(1).unwrap_or(&t.line).trim().chars().take(60).collect::<String>());
        }
    }
    println!("{} distinct line shapes", seen.len());
    for l in w.talk_feed.iter().rev().take(25) {
        println!("[{}] {}", l.tone, l.line);
    }
}
