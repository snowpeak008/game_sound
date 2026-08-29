//! Windows worker-process containment based on Job Objects.

use std::{io, os::windows::io::AsRawHandle, process::Child};

use win32job::{ExtendedLimitInfo, Job};

/// Owns a Windows Job Object configured to terminate every assigned process
/// when the supervisor is dropped.
#[derive(Debug)]
pub struct WindowsJobSupervisor {
    job: Job,
}

impl WindowsJobSupervisor {
    /// Creates a containment boundary with kill-on-close and an unprivileged
    /// scheduling-class resource limit. A higher-level timeout can terminate
    /// the entire tree by dropping this value.
    ///
    /// # Errors
    ///
    /// Returns an invalid-input error if the class would require elevated
    /// privilege, or the underlying Windows error if the Job Object or its
    /// limits cannot be created.
    pub fn with_scheduling_class(scheduling_class: u8) -> io::Result<Self> {
        if scheduling_class > 5 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "scheduling classes above 5 require elevated privilege",
            ));
        }

        let mut limits = ExtendedLimitInfo::new();
        limits
            .limit_kill_on_job_close()
            .limit_scheduling_class(scheduling_class);
        let job = Job::create_with_limit_info(&limits).map_err(io::Error::from)?;
        Ok(Self { job })
    }

    /// Assigns a suspended-by-protocol child before it is allowed to create
    /// descendants. Descendants inherit membership in the Job Object.
    ///
    /// # Errors
    ///
    /// Returns the Windows assignment error when the process cannot enter the
    /// Job Object.
    pub fn assign_child(&self, child: &Child) -> io::Result<()> {
        let process_handle = child.as_raw_handle() as isize;
        self.job
            .assign_process(process_handle)
            .map_err(io::Error::from)
    }
}

#[cfg(test)]
mod tests {
    use super::WindowsJobSupervisor;

    #[test]
    fn rejects_privileged_scheduling_class() {
        assert!(WindowsJobSupervisor::with_scheduling_class(6).is_err());
    }
}
