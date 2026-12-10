use crate::AppState;
use crate::analytics::read_records;
use crate::utils::{first_str, format_bytes, record_time};
use chrono::{Local, TimeDelta, Utc};
use clap::Parser;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Parser)]
#[command(name = "")]
enum Command {
    List,
    Reload,
    Stats { days: u32 },
    Recent { n: usize },
    Health,
    Quit,
}

pub fn console(state: AppState) -> bool {
    for line in std::io::stdin().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }

        let args = std::iter::once("").chain(line.split_whitespace());
        match Command::try_parse_from(args) {
            Ok(Command::List) => list(&state),
            Ok(Command::Reload) => reload(&state),
            Ok(Command::Stats { days }) => stats(days),
            Ok(Command::Recent { n }) => recent(n),
            Ok(Command::Health) => health(),
            Ok(Command::Quit) => return true,
            Err(e) => {
                let _ = e.print();
            }
        }
    }
    tracing::warn!("console input closed, serving without it");
    false
}

fn list(state: &AppState) {
    tracing::info!("Listing packs...");
    let public_url = state.config.read().unwrap().public_url.clone();

    for pack in state.packs.blocking_read().values() {
        tracing::info!("{} ({})", pack.name, format_bytes(&pack.size));
        tracing::info!("  uuid: {}", pack.uuid);
        tracing::info!("  sha1: {}", pack.sha1);
        tracing::info!("  url: {}/{}.zip", public_url, pack.sha1);
    }
}

fn reload(state: &AppState) {
    if let Err(e) = tokio::runtime::Handle::current().block_on(state.reload("reload")) {
        tracing::error!("reload: failed to read packs, keeping current set: {e}");
    }
}

fn stats(days: u32) {
    let since = Utc::now() - TimeDelta::days(days.into());
    let records: Vec<Value> = read_records()
        .into_iter()
        .filter(|r| record_time(r).is_some_and(|t| t >= since))
        .collect();

    if records.is_empty() {
        return tracing::info!("No requests in the last {days} day(s)");
    }

    let (served, errors): (Vec<&Value>, Vec<&Value>) = records
        .iter()
        .partition(|r| r["status"].as_u64().is_some_and(|s| s < 400));

    let complete: Vec<&Value> = served
        .iter()
        .copied()
        .filter(|r| r["complete"] == true)
        .collect();

    let players: HashSet<&str> = served
        .iter()
        .filter_map(|r| r["player_uuid"].as_str().or(r["ip"].as_str()))
        .collect();

    let bytes: u64 = served.iter().filter_map(|r| r["bytes"].as_u64()).sum();
    let total_ms: u64 = complete
        .iter()
        .filter_map(|r| r["duration_ms"].as_u64())
        .sum();

    let mut per_pack: BTreeMap<&str, (usize, usize)> = BTreeMap::new();

    for r in &served {
        let entry = per_pack
            .entry(r["pack"].as_str().unwrap_or("?"))
            .or_default();
        entry.0 += 1;
        entry.1 += usize::from(r["complete"] == true);
    }

    tracing::info!("Stats for the last {days} day(s):");
    tracing::info!(
        "  Requests: {} ({} complete, {} incomplete, {} errors)",
        records.len(),
        complete.len(),
        served.len() - complete.len(),
        errors.len()
    );
    tracing::info!("  Unique players: {}", players.len());
    tracing::info!("  Data sent: {:.1} MB", bytes as f64 / 1024.0 / 1024.0);

    if !complete.is_empty() {
        tracing::info!("  Avg duration: {} ms", total_ms / complete.len() as u64);
    }

    if !per_pack.is_empty() {
        tracing::info!("  Per pack:");

        for (pack, (downloads, done)) in per_pack {
            tracing::info!("    {pack}: {downloads} downloads, {done} complete");
        }
    }
}

fn recent(n: usize) {
    let records = read_records();

    if records.is_empty() {
        tracing::info!("No requests yet");
        return;
    }

    for r in records.iter().rev().take(n) {
        let time = record_time(r).map_or("?".into(), |t| {
            t.with_timezone(&Local)
                .format("%Y/%m/%d %H:%M:%S")
                .to_string()
        });
        let who = first_str(r, &["player", "ip"]);
        let pack = first_str(r, &["pack", "sha1"]);
        let bytes = r["bytes"].as_u64().unwrap_or(0);
        let incomplete = if r["complete"] == true {
            ""
        } else {
            " (incomplete)"
        };

        tracing::info!(
            "{time}  {who}  {pack}  {}  {bytes} bytes{incomplete}",
            r["status"]
        );
    }
}

fn health() {
    let Ok(mut sys) = System::new() else {
        tracing::info!("Couldn't read system info");
        return;
    };

    let pid = sysinfo::Pid::from_u32(std::process::id());
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);

    if let Some(p) = sys.process(pid) {
        tracing::info!("RSS Memory: {} MB", p.memory() / 1024 / 1024);
        tracing::info!("Virtual Memory: {} MB", p.virtual_memory() / 1024 / 1024);
    }
}
