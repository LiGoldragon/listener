use crate::Notify_Data;
use listener_library::{Detail, Failure, Program, Text};
use std::{collections::HashMap, process::Stdio};
use tokio::{io::AsyncWriteExt, process::Command};

pub trait Delivering {
    async fn deliver(self, text: Text) -> Result<(), Failure>;
}
impl Delivering for Program {
    async fn deliver(self, text: Text) -> Result<(), Failure> {
        let mut child = Command::new(self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| Failure::ProgramUnstarted(Detail(error.to_string())))?;
        let mut stdin = child.stdin.take().ok_or(Failure::ProgramWithoutInput)?;
        let written = stdin.write_all(text.0.as_bytes()).await;
        drop(stdin);
        let status = child
            .wait()
            .await
            .map_err(|error| Failure::ProgramUnobserved(Detail(error.to_string())))?;
        if status.success() {
            written.map_err(|error| Failure::TextUnsupplied(Detail(error.to_string())))?;
            Ok(())
        } else {
            Err(Failure::ProgramEnded(Detail(status.to_string())))
        }
    }
}

pub trait NotifyingDesktop {
    async fn notify(self) -> Result<(), Failure>;
}
/// The notification is shown with the words the Nexus rendered; nothing is
/// composed here.
impl NotifyingDesktop for Notify_Data {
    async fn notify(self) -> Result<(), Failure> {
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
