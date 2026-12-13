use std::{collections::HashMap, fs, io, time::Instant};

#[derive(Clone, Default)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub ticks: u64,
    pub started: u64,
    pub memory: u64,
    pub cpu: f64,
}

// The comm field is parenthesized and may itself contain spaces or parentheses.
pub fn parse_process(stat: &str) -> Option<Process> {
    let (pid, rest) = stat.split_once(' ')?;
    let end = rest.rfind(')')?;
    let fields: Vec<_> = rest.get(end + 1..)?.split_whitespace().collect();
    Some(Process {
        pid: pid.parse().ok()?,
        name: rest.get(1..end)?.to_string(),
        ticks: fields
            .get(11)?
            .parse::<u64>()
            .ok()?
            .saturating_add(fields.get(12)?.parse().ok()?),
        started: fields.get(19)?.parse().ok()?,
        ..Process::default()
    })
}

#[derive(Default)]
pub struct Sample {
    pub cpu: f64,
    pub memory: u64,
    pub memory_total: u64,
    pub swap: u64,
    pub swap_total: u64,
    pub received: f64,
    pub sent: f64,
    pub processes: Vec<Process>,
    pub ready: bool,
}

#[derive(Default)]
pub struct Reader {
    previous: Option<(Instant, u64, u64, u64, u64)>,
    processes: HashMap<u32, (u64, u64)>,
}

pub fn cpu_times(line: &str) -> Option<(u64, u64)> {
    // guest and guest_nice are already counted in user and nice.
    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if values.len() < 4 {
        return None;
    }
    Some((
        values.iter().sum(),
        values[3] + values.get(4).copied().unwrap_or(0),
    ))
}

impl Reader {
    pub fn read(&mut self) -> io::Result<Sample> {
        let stat = fs::read_to_string("/proc/stat")?;
        let (total, idle) = cpu_times(stat.lines().next().unwrap_or_default())
            .ok_or_else(|| io::Error::other("Cannot read CPU counters"))?;
        let mem = fs::read_to_string("/proc/meminfo")?;
        let values: HashMap<_, _> = mem
            .lines()
            .filter_map(|line| {
                let (key, value) = line.split_once(':')?;
                Some((
                    key,
                    value.split_whitespace().next()?.parse::<u64>().ok()? * 1024,
                ))
            })
            .collect();
        let get = |key| values.get(key).copied().unwrap_or(0);
        let memory_total = get("MemTotal");
        let swap_total = get("SwapTotal");
        let net = fs::read_to_string("/proc/net/dev")?;
        let (mut rx, mut tx) = (0u64, 0u64);
        for line in net.lines().skip(2) {
            let Some((name, counters)) = line.split_once(':') else {
                continue;
            };
            if name.trim() == "lo" {
                continue;
            }
            let fields: Vec<_> = counters.split_whitespace().collect();
            rx = rx.saturating_add(fields.first().and_then(|s| s.parse().ok()).unwrap_or(0));
            tx = tx.saturating_add(fields.get(8).and_then(|s| s.parse().ok()).unwrap_or(0));
        }
        let now = Instant::now();
        let mut sample = Sample {
            memory: memory_total.saturating_sub(get("MemAvailable")),
            memory_total,
            swap: swap_total.saturating_sub(get("SwapFree")),
            swap_total,
            ready: self.previous.is_some(),
            ..Sample::default()
        };
        let mut delta = 0;
        if let Some((time, old_total, old_idle, old_rx, old_tx)) = self.previous {
            delta = total.saturating_sub(old_total);
            if delta > 0 {
                sample.cpu = 100.0 * delta.saturating_sub(idle.saturating_sub(old_idle)) as f64
                    / delta as f64;
            }
            let elapsed = now.duration_since(time).as_secs_f64().max(0.001);
            sample.received = rx.saturating_sub(old_rx) as f64 / elapsed;
            sample.sent = tx.saturating_sub(old_tx) as f64 / elapsed;
        }
        let mut current = HashMap::new();
        for entry in fs::read_dir("/proc")?.flatten() {
            if entry.file_name().to_string_lossy().parse::<u32>().is_err() {
                continue;
            }
            let path = entry.path();
            let Some(mut process) = fs::read_to_string(path.join("stat"))
                .ok()
                .and_then(|s| parse_process(&s))
            else {
                continue;
            };
            if let Ok(status) = fs::read_to_string(path.join("status")) {
                process.memory = status
                    .lines()
                    .find_map(|line| {
                        line.strip_prefix("VmRSS:")
                            .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
                    })
                    .unwrap_or(0)
                    * 1024;
            }
            if let Some(&(started, ticks)) = self.processes.get(&process.pid) {
                if started == process.started && delta > 0 {
                    process.cpu = (100.0 * process.ticks.saturating_sub(ticks) as f64
                        / delta as f64)
                        .min(100.0);
                }
            }
            current.insert(process.pid, (process.started, process.ticks));
            sample.processes.push(process);
        }
        self.processes = current;
        self.previous = Some((now, total, idle, rx, tx));
        Ok(sample)
    }
}

pub fn terminate(process: &Process) -> io::Result<()> {
    let current = parse_process(&fs::read_to_string(format!("/proc/{}/stat", process.pid))?)
        .ok_or_else(|| io::Error::other("Process is no longer available"))?;
    if current.started != process.started {
        return Err(io::Error::other(
            "Process has changed; refresh and try again",
        ));
    }
    let output = std::process::Command::new("kill")
        .args(["-TERM", "--", &process.pid.to_string()])
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn process_name_and_field_offsets() {
        let p = parse_process(
            "42 (a tricky ) name) S 1 2 3 4 5 6 7 8 9 10 123 45 0 0 0 0 1 0 987 4096 7",
        )
        .unwrap();
        assert_eq!(
            (p.pid, p.name.as_str(), p.ticks, p.started),
            (42, "a tricky ) name", 168, 987)
        );
        assert!(parse_process("42 (gone) S").is_none());
    }
    #[test]
    fn excludes_guest_and_counts_iowait_as_idle() {
        assert_eq!(
            cpu_times("cpu 100 20 30 400 50 6 7 8 10 5"),
            Some((621, 450))
        );
    }
    #[test]
    fn terminates_only_the_expected_process() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let mut process =
            parse_process(&fs::read_to_string(format!("/proc/{}/stat", child.id())).unwrap())
                .unwrap();
        process.started += 1;
        assert!(terminate(&process).is_err());
        assert!(child.try_wait().unwrap().is_none());
        process.started -= 1;
        terminate(&process).unwrap();
        assert!(!child.wait().unwrap().success());
    }

    #[test]
    fn live_proc_sample() {
        let mut reader = Reader::default();
        let first = reader.read().unwrap();
        assert!(first.memory_total > 0);
        assert!(!first.ready);
        assert!(first.processes.iter().any(|p| p.pid == std::process::id()));
        let second = reader.read().unwrap();
        assert!(second.ready);
        assert!((0.0..=100.0).contains(&second.cpu));
    }
}
