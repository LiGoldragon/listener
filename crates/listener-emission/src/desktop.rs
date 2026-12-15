use crate::Notify_Data;
use listener_library::{DesktopDeadline, Detail, Failure, Program, Text};
use rustix::process::{Pid, Signal, kill_process_group};
use std::{collections::HashMap, process::Stdio, time::Duration};
use tokio::{
    io::AsyncWriteExt,
    process::{Child, Command},
    time::timeout,
};

/// The time a desktop operation has, from the deadline its emission carries.
trait Bounding {
    fn bound(&self) -> Duration;
}
impl Bounding for DesktopDeadline {
    fn bound(&self) -> Duration {
        // The configuration is validated before it enters Matrix.
        Duration::from_secs(u64::try_from(self.0.0).unwrap_or_default())
    }
}

/// The process group a child leads, which holds the child and everything it
/// started.
trait Leading {
    fn group(&self) -> Option<Pid>;
}
impl Leading for Child {
    fn group(&self) -> Option<Pid> {
        Pid::from_raw(i32::try_from(self.id()?).ok()?)
    }
}

pub trait Delivering {
    /// Hands the text to the program on its standard input, all within the
    /// deadline. A program still running when the deadline passes is killed
    /// with every process of its group, and the deadline is reached. The
    /// program is not otherwise stopped: it is not tied to this process, so
    /// one left running when the translator or the Nexus dies completes.
    async fn deliver(self, text: Text, deadline: DesktopDeadline) -> Result<(), Failure>;
}
impl Delivering for Program {
    async fn deliver(self, text: Text, deadline: DesktopDeadline) -> Result<(), Failure> {
        let mut child = Command::new(self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|error| Failure::ProgramUnstarted(Detail(error.to_string())))?;
        let Some(mut stdin) = child.stdin.take() else {
            child.kill_group().await;
            return Err(Failure::ProgramWithoutInput);
        };
        let finished = timeout(deadline.bound(), async {
            let written = stdin.write_all(text.0.as_bytes()).await;
            drop(stdin);
            child.wait().await.map(|status| (written, status))
        })
        .await;
        let (written, status) = match finished {
            Ok(waited) => {
                waited.map_err(|error| Failure::ProgramUnobserved(Detail(error.to_string())))?
            }
            Err(_) => {
                child.kill_group().await;
                return Err(Failure::DeadlineReached);
            }
        };
        if status.success() {
            written.map_err(|error| Failure::TextUnsupplied(Detail(error.to_string())))?;
            Ok(())
        } else {
            Err(Failure::ProgramEnded(Detail(status.to_string())))
        }
    }
}

trait KillingGroup {
    /// Kills the child's whole process group and reaps the child.
    async fn kill_group(&mut self);
}
impl KillingGroup for Child {
    async fn kill_group(&mut self) {
        if let Some(group) = self.group() {
            let _ = kill_process_group(group, Signal::KILL);
        }
        let _ = self.wait().await;
    }
}

pub trait NotifyingDesktop {
    /// Shows the notification, within the deadline it carries.
    async fn notify(self) -> Result<(), Failure>;
}
trait ShowingNotification {
    async fn shown(self) -> Result<(), Failure>;
}
impl NotifyingDesktop for Notify_Data {
    async fn notify(self) -> Result<(), Failure> {
        timeout(self.desktop_deadline.bound(), self.shown())
            .await
            .unwrap_or(Err(Failure::DeadlineReached))
    }
}
/// The notification is shown with the words the Nexus rendered; nothing is
/// composed here.
impl ShowingNotification for Notify_Data {
    async fn shown(self) -> Result<(), Failure> {
        // The notification standard treats body text as an optional markup fragment.
        let body = self
            .notice_body
            .0
            .0
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let connection = zbus::Connection::session()
            .await
            .map_err(|error| Failure::BusUnreachable(Detail(error.to_string())))?;
        let hints = HashMap::<&str, zbus::zvariant::Value<'_>>::new();
        let message = connection
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    self.application_name.0.0.0.as_str(),
                    0u32,
                    "",
                    self.notice_title.0.0.as_str(),
                    body,
                    Vec::<&str>::new(),
                    hints,
                    -1i32,
                ),
            )
            .await
            .map_err(|error| Failure::NotificationFailed(Detail(error.to_string())))?;
        message
            .body()
            .deserialize::<u32>()
            .map_err(|_| Failure::NotificationUnidentified)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::{Path, PathBuf},
        time::Instant,
    };

    /// A directory of its own, holding the program a test runs and what it records.
    fn directory(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!("desktop-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn program(directory: &Path, script: &str) -> Program {
        let path = directory.join("program");
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Program(path.to_string_lossy().into_owned())
    }

    /// Delivers to the program, trying again while another test's fork still
    /// holds the script's write descriptor open: the kernel refuses to execute
    /// a file open for writing ("Text file busy") until that fork has executed.
    async fn delivered(program: &Program, text: &str, seconds: i64) -> Result<(), Failure> {
        let mut attempts = 0;
        loop {
            let outcome = Program(program.0.clone())
                .deliver(Text(text.to_owned()), deadline(seconds))
                .await;
            attempts += 1;
            match outcome {
                Err(Failure::ProgramUnstarted(Detail(ref detail)))
                    if detail.contains("Text file busy") && attempts < 50 =>
                {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                other => return other,
            }
        }
    }

    fn deadline(seconds: i64) -> DesktopDeadline {
        DesktopDeadline(listener_library::Seconds(seconds))
    }

    fn recorded(directory: &Path, name: &str) -> String {
        fs::read_to_string(directory.join(name))
            .unwrap()
            .trim()
            .to_owned()
    }

    /// Whether the process lives: a zombie is dead, only not yet reaped.
    fn alive(process: &str) -> bool {
        fs::read_to_string(format!("/proc/{process}/stat")).is_ok_and(|stat| {
            stat.rsplit(')')
                .next()
                .is_some_and(|rest| !rest.trim_start().starts_with('Z'))
        })
    }

    #[tokio::test]
    async fn a_program_still_running_at_the_deadline_is_killed_with_what_it_started() {
        let directory = directory("killed");
        let program = program(
            &directory,
            &format!(
                "echo $$ > {0}/child\nsleep 60 &\necho $! > {0}/grandchild\nsleep 60",
                directory.display()
            ),
        );
        let started = Instant::now();
        let delivered = delivered(&program, "text", 1).await;
        let elapsed = started.elapsed();
        assert_eq!(delivered, Err(Failure::DeadlineReached));
        assert!(elapsed >= Duration::from_secs(1), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(3), "{elapsed:?}");
        for name in ["child", "grandchild"] {
            let process = recorded(&directory, name);
            let waiting = Instant::now();
            while alive(&process) && waiting.elapsed() < Duration::from_secs(2) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            assert!(!alive(&process), "{name} {process} outlived the deadline");
        }
        fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_program_that_ends_in_time_has_delivered() {
        let directory = directory("delivered");
        let program = program(
            &directory,
            &format!("cat > {}/received", directory.display()),
        );
        let delivered = delivered(&program, "some words", 5).await;
        assert_eq!(delivered, Ok(()));
        assert_eq!(recorded(&directory, "received"), "some words");
        fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_program_that_ends_unsuccessfully_is_not_a_deadline() {
        let directory = directory("unsuccessful");
        let program = program(&directory, "cat > /dev/null\nexit 3");
        let delivered = delivered(&program, "text", 5).await;
        assert!(
            matches!(delivered, Err(Failure::ProgramEnded(_))),
            "{delivered:?}"
        );
        fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_program_not_reading_its_input_is_killed_at_the_deadline() {
        let directory = directory("unread");
        let program = program(&directory, "sleep 60");
        // More than a pipe holds, so the writing itself waits on the program.
        let text = "x".repeat(1 << 20);
        let started = Instant::now();
        let delivered = delivered(&program, &text, 1).await;
        assert_eq!(delivered, Err(Failure::DeadlineReached));
        assert!(started.elapsed() < Duration::from_secs(3));
        fs::remove_dir_all(&directory).unwrap();
    }
}
