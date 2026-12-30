//! Which process left something behind, and whether it still runs.
//!
//! A process id is reused, and means nothing on another machine, in another
//! container or after a restart. So a process is known by three things: its id,
//! when it started, and a hash naming the place in which both can be compared.
//! Only Linux says all three; elsewhere no process is known, and nothing is
//! concluded about one.

use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Process {
    pub(crate) id: u32,
    /// Clock ticks between the kernel's start and the process's.
    pub(crate) started: u64,
    pub(crate) place: String,
}

/// The length of [`Process::place`], in lowercase hex digits.
pub(crate) const PLACE_LEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Life {
    Running,
    Gone,
    /// Its id cannot be looked up from here.
    Elsewhere,
    /// The system does not say.
    Unknown,
}

impl Process {
    pub(crate) fn own() -> Option<&'static Process> {
        static OWN: OnceLock<Option<Process>> = OnceLock::new();
        OWN.get_or_init(system::own).as_ref()
    }

    pub(crate) fn life(&self) -> Life {
        self.life_with(Process::own(), &system::started)
    }

    fn life_with(
        &self,
        own: Option<&Process>,
        started: &dyn Fn(u32) -> std::io::Result<Option<u64>>,
    ) -> Life {
        match own {
            None => Life::Unknown,
            Some(own) if own.place != self.place => Life::Elsewhere,
            Some(_) => match started(self.id) {
                Ok(Some(ticks)) if ticks == self.started => Life::Running,
                Ok(_) => Life::Gone,
                Err(_) => Life::Unknown,
            },
        }
    }
}

/// When this process started, as Unix seconds, for a reader; never compared.
pub(crate) fn own_start_unix() -> Option<i64> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let boot: i64 = stat
        .lines()
        .find_map(|l| l.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()?;
    // `/proc` counts in USER_HZ, which is 100 on every target urzua is built for.
    Some(boot + i64::try_from(Process::own()?.started / 100).ok()?)
}

#[cfg(target_os = "linux")]
mod system {
    use super::{Process, PLACE_LEN};
    use std::io;

    pub(super) fn own() -> Option<Process> {
        let id = std::process::id();
        // A `/proc` mounted from another process namespace numbers processes
        // differently, and one with `hidepid` shows a running process as absent.
        if std::fs::read_link("/proc/self").ok()?.to_str()? != id.to_string()
            || hides_processes(&std::fs::read_to_string("/proc/self/mounts").ok()?)
        {
            return None;
        }
        let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
        let processes = std::fs::read_link("/proc/self/ns/pid").ok()?;
        // Start times are read through the time namespace; an old kernel has none.
        let time = std::fs::read_link("/proc/self/ns/time").unwrap_or_default();
        let place = format!("{}|{}|{}", boot.trim(), processes.display(), time.display());
        let mut place = crate::sha256_hex_of_str(&place);
        place.truncate(PLACE_LEN);
        Some(Process {
            id,
            started: started(id).ok()??,
            place,
        })
    }

    pub(super) fn hides_processes(mounts: &str) -> bool {
        let proc_mount = mounts.lines().rev().find_map(|l| {
            let fields: Vec<&str> = l.split(' ').collect();
            (fields.get(1) == Some(&"/proc")).then(|| fields.get(3).copied().unwrap_or(""))
        });
        proc_mount.is_none_or(|options| {
            options
                .split(',')
                .filter_map(|o| o.strip_prefix("hidepid="))
                .any(|v| v != "0" && v != "off")
        })
    }

    /// When the process `id` started; `None` when no such process runs. One that
    /// has ended and is only waiting for its parent to read its exit is not running.
    pub(super) fn started(id: u32) -> io::Result<Option<u64>> {
        const NO_SUCH_PROCESS: i32 = 3;
        let stat = match std::fs::read(format!("/proc/{id}/stat")) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    || e.raw_os_error() == Some(NO_SUCH_PROCESS) =>
            {
                return Ok(None)
            }
            Err(e) => return Err(e),
        };
        parse_stat(&stat).ok_or_else(|| io::Error::other("unexpected /proc stat line"))
    }

    /// `Some(None)` for a process that has ended, `None` for a line that is not one.
    pub(super) fn parse_stat(stat: &str) -> Option<Option<u64>> {
        // The command name, in parentheses, may itself hold spaces and parentheses.
        let fields: Vec<&str> = stat
            .get(stat.rfind(')')? + 1..)?
            .split_whitespace()
            .collect();
        let started = fields.get(19)?.parse().ok()?;
        Some((!matches!(fields[0], "Z" | "X" | "x")).then_some(started))
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use super::Process;

    pub(super) fn own() -> Option<Process> {
        None
    }

    pub(super) fn started(_id: u32) -> std::io::Result<Option<u64>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(id: u32, started: u64, place: &str) -> Process {
        Process {
            id,
            started,
            place: place.to_string(),
        }
    }

    #[test]
    fn a_reused_id_is_not_the_process_and_another_place_or_no_answer_says_nothing() {
        let own = process(1, 5, "here");
        let left = process(7, 100, "here");
        let life = |left: &Process, own: Option<&Process>, now: Option<u64>| {
            left.life_with(own, &|id| {
                assert_eq!(id, 7);
                Ok(now)
            })
        };
        assert_eq!(life(&left, Some(&own), Some(100)), Life::Running);
        assert_eq!(life(&left, Some(&own), Some(200)), Life::Gone);
        assert_eq!(life(&left, Some(&own), None), Life::Gone);
        assert_eq!(life(&left, None, None), Life::Unknown);
        let elsewhere = process(7, 100, "there");
        assert_eq!(life(&elsewhere, Some(&own), None), Life::Elsewhere);
        let refused = |_| Err(std::io::ErrorKind::PermissionDenied.into());
        assert_eq!(left.life_with(Some(&own), &refused), Life::Unknown);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_runs_and_an_ended_child_does_not_even_before_it_is_waited_for() {
        let own = Process::own().expect("Linux says which process this is");
        assert_eq!(own.life(), Life::Running);
        assert_eq!(own.place.len(), PLACE_LEN);
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let of = |started| process(child.id(), started, &own.place);
        let started = system::started(child.id()).unwrap().unwrap();
        assert_eq!(of(started).life(), Life::Running);
        assert_eq!(of(started + 1).life(), Life::Gone);
        let left = of(started);
        child.kill().unwrap();
        // Killed, not yet waited for: the id still answers until `wait`.
        while left.life() == Life::Running {
            std::thread::yield_now();
        }
        assert!(std::path::Path::new(&format!("/proc/{}", child.id())).exists());
        child.wait().unwrap();
        assert_eq!(left.life(), Life::Gone);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_stat_line_is_read_past_a_name_with_parentheses_and_hidepid_is_seen() {
        let line = |state: &str| {
            format!("9 (a) b) {state} 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 4242 20")
        };
        assert_eq!(system::parse_stat(&line("S")), Some(Some(4242)));
        assert_eq!(system::parse_stat(&line("Z")), Some(None));
        assert_eq!(system::parse_stat("9 (a) S 1"), None);
        let mount =
            |options: &str| format!("/dev/a / ext4 rw 0 0\nproc /proc proc {options} 0 0\n");
        for (options, hides) in [
            ("rw,nosuid", false),
            ("rw,hidepid=0", false),
            ("rw,hidepid=off", false),
            ("rw,hidepid=2", true),
            ("rw,hidepid=invisible", true),
        ] {
            assert_eq!(system::hides_processes(&mount(options)), hides, "{options}");
        }
        assert!(system::hides_processes("/dev/a / ext4 rw 0 0\n"));
    }
}
