//! Live CPU and memory use of each running VM's QEMU process.

use std::time::Duration;

use serde::Serialize;
use specta::Type;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use uuid::Uuid;

use super::Supervisor;

/// How often the QEMU processes are sampled.
pub const STATS_INTERVAL: Duration = Duration::from_secs(2);

/// One sample of a VM's QEMU process.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct VmSample {
    pub id: Uuid,
    /// CPU use in percent of one host core, like Activity Monitor (400 = four cores
    /// busy). The first sample of a run is 0: it needs two readings.
    pub cpu_percent: f32,
    /// Resident memory of the QEMU process, in bytes.
    #[specta(type = f64)]
    pub rss_bytes: u64,
}

/// Samples processes by pid; keeps the previous reading for CPU use.
pub struct Sampler {
    sys: Option<System>,
}

impl Default for Sampler {
    fn default() -> Self {
        Sampler::new()
    }
}

impl Sampler {
    pub fn new() -> Sampler {
        Sampler {
            sys: System::new().ok(),
        }
    }

    /// One sample per VM whose process is alive; dead pids are left out.
    pub fn sample(&mut self, vms: &[(Uuid, u32)]) -> Vec<VmSample> {
        let Some(sys) = self.sys.as_mut() else {
            return Vec::new();
        };
        let pids: Vec<Pid> = vms.iter().map(|&(_, p)| Pid::from_u32(p)).collect();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&pids),
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        vms.iter()
            .filter_map(|&(id, pid)| {
                let p = sys.process(Pid::from_u32(pid))?;
                Some(VmSample {
                    id,
                    cpu_percent: p.cpu_usage().max(0.0),
                    rss_bytes: p.memory(),
                })
            })
            .collect()
    }
}

impl Supervisor {
    /// The pid of each VM whose QEMU runs.
    pub fn active_pids(&self) -> Vec<(Uuid, u32)> {
        self.lock_vms()
            .iter()
            .filter(|(_, e)| e.state.is_active())
            .filter_map(|(id, e)| Some((*id, e.pid?)))
            .collect()
    }

    /// Samples every running VM each `every` and calls `emit` with the samples (not
    /// called when no VM runs). Runs until the returned future is dropped.
    pub async fn sample_stats(&self, every: Duration, mut emit: impl FnMut(Vec<VmSample>)) {
        let mut sampler = Sampler::new();
        let mut tick = tokio::time::interval(every);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let pids = self.active_pids();
            if pids.is_empty() {
                continue;
            }
            let stats = sampler.sample(&pids);
            if !stats.is_empty() {
                emit(stats);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_live_processes_only() {
        let me = Uuid::new_v4();
        let gone = Uuid::new_v4();
        let mut s = Sampler::new();
        let vms = [(me, std::process::id()), (gone, u32::MAX - 7)];
        let first = s.sample(&vms);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].id, me);
        assert!(first[0].rss_bytes > 1 << 20, "{first:?}");
        // Burn some CPU, then the second reading shows it.
        let until = std::time::Instant::now() + Duration::from_millis(300);
        let mut x = 0u64;
        while std::time::Instant::now() < until {
            x = x.wrapping_mul(31).wrapping_add(1);
        }
        std::hint::black_box(x);
        let second = s.sample(&vms);
        assert!(second[0].cpu_percent > 10.0, "{second:?}");
    }

    #[tokio::test]
    async fn nothing_is_sent_while_no_vm_runs() {
        let sup = Supervisor::new();
        assert!(sup.active_pids().is_empty());
        let mut calls = 0;
        let _ = tokio::time::timeout(
            Duration::from_millis(80),
            sup.sample_stats(Duration::from_millis(10), |_| calls += 1),
        )
        .await;
        assert_eq!(calls, 0);
    }
}
