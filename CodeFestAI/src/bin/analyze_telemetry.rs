use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use CodeFestAI::report::utc_date_from_unix_ms;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
struct GroupKey {
    server_version: String,
    bot_version: String,
    bot_build_id: String,
    run_mode: String,
}

#[derive(Default)]
struct Stats {
    files: u64,
    ticks: u64,
    decision_total_us: u128,
    decision_max_us: u128,
    matches: u64,
    wins: u64,
    draws: u64,
    losses: u64,
    modes: BTreeMap<String, u64>,
    actions: BTreeMap<String, u64>,
}

#[derive(Default)]
struct MatchResult {
    ended: bool,
    winner: Option<u64>,
    reason: String,
}

struct FileAnalysis {
    path: PathBuf,
    key: GroupKey,
    team: String,
    team_id: Option<u64>,
    room: String,
    matches: Vec<MatchResult>,
    stats: Stats,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrainingRow<'a> {
    kind: &'static str,
    source_file: &'a str,
    server_version: &'a str,
    bot_version: &'a str,
    bot_build_id: &'a str,
    run_mode: &'a str,
    team: &'a str,
    team_id: Option<u64>,
    room: &'a str,
    match_index: Option<usize>,
    match_outcome: &'a str,
    winner: Option<u64>,
    end_reason: &'a str,
    tick: u64,
    mode: &'a str,
    decision_us: u64,
    config: Option<&'a Value>,
    state: &'a Value,
    command: &'a Value,
    predicted_enemy_positions: &'a Value,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("[analyze] {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let logs_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("logs");
    let input = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| logs_dir.clone());
    let output = match args.next() {
        Some(path) => PathBuf::from(path),
        None => logs_dir
            .join(utc_date_from_unix_ms(unix_time_ms()))
            .join("analysis")
            .join(format!("training-data-{}.jsonl", unix_time_ms())),
    };
    if args.next().is_some() {
        return Err(invalid_input(
            "Cách dùng: cargo run --release --bin analyze_telemetry -- [logs-hoặc-file] [dataset.jsonl]",
        )
        .into());
    }

    let mut paths = Vec::new();
    collect_telemetry_files(&input, &mut paths)?;
    paths.sort();
    if paths.is_empty() {
        return Err(invalid_input(format!(
            "Không tìm thấy file telemetry JSONL trong {}",
            input.display()
        ))
        .into());
    }

    let mut analyses = Vec::with_capacity(paths.len());
    let mut grouped = BTreeMap::<GroupKey, Stats>::new();
    for path in paths {
        let analysis = inspect_file(path)?;
        add_stats(grouped.entry(analysis.key.clone()).or_default(), &analysis);
        analyses.push(analysis);
    }

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    let dataset = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&output)?;
    let mut dataset = BufWriter::with_capacity(256 * 1024, dataset);
    let mut examples = 0u64;
    for analysis in &analyses {
        examples += export_examples(analysis, &mut dataset)?;
    }
    dataset.flush()?;

    let summary_path = output.with_file_name(format!(
        "{}-summary.json",
        output
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("training-data")
    ));
    let summary = summary_json(&grouped, analyses.len(), examples);
    let mut summary_file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&summary_path)?;
    serde_json::to_writer_pretty(&mut summary_file, &summary)?;
    summary_file.write_all(b"\n")?;

    println!(
        "[analyze] {} telemetry files, {} tick examples",
        analyses.len(),
        examples
    );
    for (key, stats) in &grouped {
        let average = if stats.ticks == 0 {
            0
        } else {
            (stats.decision_total_us / stats.ticks as u128) as u64
        };
        println!(
            "server={} bot={} build={} mode={} ticks={} matches={} W/D/L={}/{}/{} decide_avg/max={}us/{}us",
            key.server_version,
            key.bot_version,
            key.bot_build_id,
            key.run_mode,
            stats.ticks,
            stats.matches,
            stats.wins,
            stats.draws,
            stats.losses,
            average,
            stats.decision_max_us
        );
    }
    println!("[analyze] dataset: {}", output.display());
    println!("[analyze] summary: {}", summary_path.display());
    Ok(())
}

fn collect_telemetry_files(path: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    let metadata = fs::metadata(path)?;
    if metadata.is_file() {
        if path.extension().and_then(|ext| ext.to_str()) == Some("jsonl") {
            files.push(path.to_path_buf());
        }
        return Ok(());
    }

    if !metadata.is_dir() {
        return Err(invalid_input(format!(
            "Đầu vào không phải file/thư mục: {}",
            path.display()
        )));
    }

    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let entry_path = entry.path();
        if file_type.is_dir() {
            collect_telemetry_files(&entry_path, files)?;
        } else if file_type.is_file()
            && entry_path
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with("telemetry-") && name.ends_with(".jsonl"))
                .unwrap_or(false)
        {
            files.push(entry_path);
        }
    }
    Ok(())
}

fn inspect_file(path: PathBuf) -> Result<FileAnalysis, Box<dyn Error>> {
    let mut analysis = FileAnalysis {
        path: path.clone(),
        key: GroupKey {
            server_version: "unknown".into(),
            bot_version: "unknown".into(),
            bot_build_id: "unknown".into(),
            run_mode: "unknown".into(),
        },
        team: String::new(),
        team_id: None,
        room: String::new(),
        matches: Vec::new(),
        stats: Stats::default(),
    };
    let mut active_match = None;

    scan_records(&path, |record| {
        match record
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "session" => {
                set_string(&mut analysis.key.server_version, &record, "serverVersion");
                set_string(&mut analysis.key.bot_version, &record, "botVersion");
                set_string(&mut analysis.key.bot_build_id, &record, "botBuildId");
                set_string(&mut analysis.key.run_mode, &record, "runMode");
                set_string(&mut analysis.team, &record, "team");
            }
            "welcome" => {
                set_string(&mut analysis.key.server_version, &record, "serverVersion");
                if analysis.key.server_version == "unknown"
                    && let Some(version) = record.get("version").and_then(Value::as_str)
                {
                    analysis.key.server_version = version.to_owned();
                }
                analysis.team_id = record
                    .get("teamId")
                    .or_else(|| record.get("team_id"))
                    .and_then(Value::as_u64);
                set_string(&mut analysis.room, &record, "room");
            }
            "start" => {
                analysis.matches.push(MatchResult::default());
                active_match = Some(analysis.matches.len() - 1);
            }
            "end" => {
                if let Some(index) = active_match.take()
                    && let Some(result) = analysis.matches.get_mut(index)
                {
                    result.ended = true;
                    result.winner = record.get("winner").and_then(Value::as_u64);
                    set_string(&mut result.reason, &record, "reason");
                }
            }
            "tick" => add_tick_stats(&mut analysis.stats, &record),
            _ => {}
        }
        Ok(())
    })?;

    analysis.stats.files = 1;
    for result in &analysis.matches {
        if !result.ended {
            continue;
        }
        analysis.stats.matches += 1;
        match match_outcome(result, analysis.team_id) {
            "win" => analysis.stats.wins += 1,
            "draw" => analysis.stats.draws += 1,
            "loss" => analysis.stats.losses += 1,
            _ => {}
        }
    }
    Ok(analysis)
}

fn add_tick_stats(stats: &mut Stats, record: &Value) {
    stats.ticks += 1;
    let decision_us = record
        .get("decisionUs")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    stats.decision_total_us += u128::from(decision_us);
    stats.decision_max_us = stats.decision_max_us.max(u128::from(decision_us));

    if let Some(mode) = record.get("mode").and_then(Value::as_str) {
        *stats.modes.entry(mode.to_owned()).or_default() += 1;
    }
    if let Some(command) = record.get("command").and_then(Value::as_object) {
        for (role, action) in command {
            let action_name = action
                .as_str()
                .map(str::to_owned)
                .or_else(|| {
                    action
                        .as_object()
                        .and_then(|object| object.keys().next().cloned())
                })
                .unwrap_or_else(|| "other".into());
            *stats
                .actions
                .entry(format!("{role}:{action_name}"))
                .or_default() += 1;
        }
    }
}

fn add_stats(target: &mut Stats, analysis: &FileAnalysis) {
    let source = &analysis.stats;
    target.files += source.files;
    target.ticks += source.ticks;
    target.decision_total_us += source.decision_total_us;
    target.decision_max_us = target.decision_max_us.max(source.decision_max_us);
    target.matches += source.matches;
    target.wins += source.wins;
    target.draws += source.draws;
    target.losses += source.losses;
    add_counts(&mut target.modes, &source.modes);
    add_counts(&mut target.actions, &source.actions);
}

fn add_counts(target: &mut BTreeMap<String, u64>, source: &BTreeMap<String, u64>) {
    for (key, value) in source {
        *target.entry(key.clone()).or_default() += value;
    }
}

fn export_examples(
    analysis: &FileAnalysis,
    writer: &mut impl Write,
) -> Result<u64, Box<dyn Error>> {
    let mut active_match = None;
    let mut config: Option<Value> = None;
    let source_file = analysis
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("telemetry.jsonl");
    let mut examples = 0u64;

    scan_records(&analysis.path, |record| {
        match record
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "welcome" | "start" => {
                if let Some(current_config) = record.get("config") {
                    config = Some(current_config.clone());
                }
                if record.get("type").and_then(Value::as_str) == Some("start") {
                    active_match = Some(active_match.map_or(0, |index: usize| index + 1));
                }
            }
            "tick" => {
                let match_index = active_match;
                let result = match_index.and_then(|index| analysis.matches.get(index));
                let outcome = result
                    .map(|result| match_outcome(result, analysis.team_id))
                    .unwrap_or("unknown");
                let winner = result
                    .filter(|result| result.ended)
                    .and_then(|result| result.winner);
                let end_reason = result
                    .filter(|result| result.ended)
                    .map(|result| result.reason.as_str())
                    .unwrap_or_default();
                let tick = record
                    .get("tick")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                let decision_us = record
                    .get("decisionUs")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                let mode = record
                    .get("mode")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let state = record.get("state").unwrap_or(&Value::Null);
                let command = record.get("command").unwrap_or(&Value::Null);

                let row = TrainingRow {
                    kind: "example",
                    source_file,
                    server_version: &analysis.key.server_version,
                    bot_version: &analysis.key.bot_version,
                    bot_build_id: &analysis.key.bot_build_id,
                    run_mode: &analysis.key.run_mode,
                    team: &analysis.team,
                    team_id: analysis.team_id,
                    room: &analysis.room,
                    match_index,
                    match_outcome: outcome,
                    winner,
                    end_reason,
                    tick,
                    mode,
                    decision_us,
                    config: config.as_ref(),
                    state,
                    command,
                    predicted_enemy_positions: record
                        .get("predictedEnemyPositions")
                        .unwrap_or(&Value::Null),
                };
                serde_json::to_writer(&mut *writer, &row)?;
                writer.write_all(b"\n")?;
                examples += 1;
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(examples)
}

fn match_outcome(result: &MatchResult, team_id: Option<u64>) -> &'static str {
    if !result.ended {
        "unknown"
    } else if result.winner.is_none() {
        "draw"
    } else if team_id.is_some() && result.winner == team_id {
        "win"
    } else if team_id.is_some() {
        "loss"
    } else {
        "unknown"
    }
}

fn summary_json(
    grouped: &BTreeMap<GroupKey, Stats>,
    file_count: usize,
    example_count: u64,
) -> Value {
    let groups = grouped
        .iter()
        .map(|(key, stats)| {
            let average = if stats.ticks == 0 {
                0
            } else {
                (stats.decision_total_us / stats.ticks as u128) as u64
            };
            json!({
                "serverVersion": key.server_version,
                "botVersion": key.bot_version,
                "botBuildId": key.bot_build_id,
                "runMode": key.run_mode,
                "files": stats.files,
                "ticks": stats.ticks,
                "matches": stats.matches,
                "wins": stats.wins,
                "draws": stats.draws,
                "losses": stats.losses,
                "decisionAverageUs": average,
                "decisionMaxUs": stats.decision_max_us,
                "modes": stats.modes,
                "actions": stats.actions,
            })
        })
        .collect::<Vec<_>>();
    json!({
        "telemetryFiles": file_count,
        "tickExamples": example_count,
        "groups": groups,
    })
}

fn scan_records(
    path: &Path,
    mut visit: impl FnMut(Value) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let reader = BufReader::new(File::open(path)?);
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let record = serde_json::from_str(&line).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}:{}: JSONL không hợp lệ: {error}",
                    path.display(),
                    index + 1
                ),
            )
        })?;
        visit(record)?;
    }
    Ok(())
}

fn set_string(target: &mut String, record: &Value, field: &str) {
    let legacy_field = match field {
        "serverVersion" => "server_version",
        "botVersion" => "bot_version",
        "botBuildId" => "bot_build_id",
        "runMode" => "run_mode",
        _ => field,
    };
    if let Some(value) = record
        .get(field)
        .or_else(|| record.get(legacy_field))
        .and_then(Value::as_str)
    {
        *target = value.to_owned();
    }
}

fn unix_time_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn invalid_input(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn outcome_requires_completed_match_and_known_team_id() {
        assert_eq!(
            match_outcome(
                &MatchResult {
                    ended: true,
                    winner: Some(1),
                    ..MatchResult::default()
                },
                Some(1)
            ),
            "win"
        );
        assert_eq!(
            match_outcome(
                &MatchResult {
                    ended: true,
                    winner: Some(2),
                    ..MatchResult::default()
                },
                Some(1)
            ),
            "loss"
        );
        assert_eq!(
            match_outcome(
                &MatchResult {
                    ended: true,
                    ..MatchResult::default()
                },
                Some(1)
            ),
            "draw"
        );
        assert_eq!(
            match_outcome(
                &MatchResult {
                    ended: true,
                    winner: Some(1),
                    ..MatchResult::default()
                },
                None
            ),
            "unknown"
        );
        assert_eq!(match_outcome(&MatchResult::default(), Some(1)), "unknown");
    }

    #[test]
    fn telemetry_exports_state_action_config_and_final_outcome() {
        let test_dir = env::temp_dir().join(format!(
            "codefest-analyzer-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&test_dir).expect("create analyzer test directory");
        let path = test_dir.join("telemetry-sample.jsonl");
        let records = [
            json!({
                "type": "session",
                "serverVersion": "1.0.5",
                "botVersion": "1.0.5",
                "botBuildId": "build-123",
                "runMode": "practice",
                "team": "Alpha"
            }),
            json!({
                "type": "welcome",
                "serverVersion": "1.0.5",
                "teamId": 1,
                "room": "2",
                "config": {"tickMs": 25}
            }),
            json!({"type": "start", "config": {"tickMs": 25}}),
            json!({
                "type": "tick",
                "tick": 7,
                "mode": "farm",
                "decisionUs": 125,
                "state": {"tick": 7},
                "command": {"staff": {"pick": "UP"}},
                "predictedEnemyPositions": []
            }),
            json!({"type": "end", "winner": 1, "reason": "test"}),
        ];
        let mut file = File::create(&path).expect("create telemetry fixture");
        for record in records {
            serde_json::to_writer(&mut file, &record).expect("serialize telemetry fixture");
            file.write_all(b"\n").expect("write fixture newline");
        }

        let analysis = inspect_file(path.clone()).expect("inspect telemetry fixture");
        let mut output = Vec::new();
        assert_eq!(
            export_examples(&analysis, &mut output).expect("export dataset"),
            1
        );
        let row: Value = serde_json::from_slice(&output).expect("parse exported dataset");
        assert_eq!(row["serverVersion"], "1.0.5");
        assert_eq!(row["matchOutcome"], "win");
        assert_eq!(row["tick"], 7);
        assert_eq!(row["config"]["tickMs"], 25);
        assert_eq!(row["command"]["staff"]["pick"], "UP");
        assert_eq!(row["predictedEnemyPositions"], json!([]));

        fs::remove_file(path).expect("remove telemetry fixture");
        fs::remove_dir(test_dir).expect("remove analyzer test directory");
    }
}
