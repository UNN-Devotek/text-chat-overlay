use std::cell::OnceCell;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use gtk::gio::{self, DBusCallFlags, DBusConnection, prelude::*};
use gtk::glib::{self, Variant};

use crate::platform::WindowError;

/// Connects at the first call.
#[derive(Clone)]
pub struct Bus(OnceCell<DBusConnection>);

impl Bus {
    pub fn session() -> Self {
        Self(OnceCell::new())
    }

    /// The unique name of a running service. Never starts it.
    pub fn owner(&self, service: &str, deadline: Instant) -> Result<String, WindowError> {
        let object = Object {
            owner: "org.freedesktop.DBus",
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
        };
        let arguments = Some((service,).to_variant());
        let (owner,) = self.call(object, "GetNameOwner", arguments, deadline)?;
        Ok(owner)
    }

    pub fn call<R: glib::variant::FromVariant>(
        &self,
        object: Object,
        method: &str,
        arguments: Option<Variant>,
        deadline: Instant,
    ) -> Result<R, WindowError> {
        let reply = self
            .connection(deadline)?
            .call_sync(
                Some(object.owner),
                object.path,
                object.interface,
                method,
                arguments.as_ref(),
                None,
                DBusCallFlags::NO_AUTO_START,
                remaining(deadline)?.as_millis() as i32,
                gio::Cancellable::NONE,
            )
            .map_err(|error| window_error(&error))?;
        reply.get().ok_or(WindowError::Unsupported)
    }

    fn connection(&self, deadline: Instant) -> Result<&DBusConnection, WindowError> {
        if self.0.get().is_none() {
            let connection = connect_until(deadline, || {
                gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
            })?;
            let _ = self.0.set(connection);
        }
        self.0.get().ok_or(WindowError::Unsupported)
    }
}

/// GDBus has no time limit for a bus that accepts the connection but never answers.
fn connect_until(
    deadline: Instant,
    connect: impl FnOnce() -> Result<DBusConnection, glib::Error> + Send + 'static,
) -> Result<DBusConnection, WindowError> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let connection = connect().inspect(|connection| connection.set_exit_on_close(false));
        let _ = sender.send(connection);
    });
    match receiver.recv_timeout(remaining(deadline)?) {
        Ok(connection) => connection.map_err(|_| WindowError::Unsupported),
        Err(_) => Err(WindowError::TimedOut),
    }
}

pub fn remaining(deadline: Instant) -> Result<Duration, WindowError> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or(WindowError::TimedOut)
}

#[derive(Clone, Copy)]
pub struct Object<'a> {
    pub owner: &'a str,
    pub path: &'a str,
    pub interface: &'a str,
}

fn window_error(error: &glib::Error) -> WindowError {
    if error.matches(gio::IOErrorEnum::TimedOut) || error.matches(gio::DBusError::NoReply) {
        WindowError::TimedOut
    } else if error.matches(gio::DBusError::ServiceUnknown)
        || error.matches(gio::DBusError::NameHasNoOwner)
    {
        WindowError::NotFound
    } else {
        WindowError::Denied
    }
}

#[cfg(test)]
pub mod tests {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;
    use std::process::{Child, Command, Stdio};
    use std::sync::Arc;
    use std::thread::JoinHandle;

    use gtk::gio::{DBusConnectionFlags, DBusInterfaceInfo, DBusNodeInfo};

    use super::super::tests::Folder;
    use super::*;

    /// Receives a function that exports another path, then path, method and arguments.
    pub type Handler = dyn Fn(&dyn Fn(&str), &str, &str, &Variant) -> Result<Option<Variant>, String>
        + Send
        + Sync;

    /// A bus of its own with one fake service. Never touches the session bus.
    pub struct PrivateBus {
        daemon: Child,
        address: String,
        service: Option<(glib::MainLoop, JoinHandle<()>)>,
    }

    impl PrivateBus {
        pub fn new() -> Self {
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().unwrap())
                .read_line(&mut address)
                .unwrap();
            Self {
                daemon,
                address: address.trim().to_owned(),
                service: None,
            }
        }

        pub fn client(&self) -> Bus {
            Bus(connect(&self.address).into())
        }

        pub fn serve(
            &mut self,
            name: &'static str,
            interfaces: &'static str,
            paths: &'static [&'static str],
            handler: Box<Handler>,
        ) {
            let address = self.address.clone();
            let handler: Arc<Handler> = handler.into();
            let (ready, started) = mpsc::channel();
            let thread = std::thread::spawn(move || {
                let context = glib::MainContext::new();
                context
                    .with_thread_default(|| {
                        let main_loop = glib::MainLoop::new(Some(&context), false);
                        let connection = connect(&address);
                        let node = Box::leak(Box::new(DBusNodeInfo::for_xml(interfaces).unwrap()));
                        for path in paths {
                            export(&connection, node.interfaces(), path, &handler);
                        }
                        let request = Some((name, 4_u32).to_variant());
                        let object = Object {
                            owner: "org.freedesktop.DBus",
                            path: "/org/freedesktop/DBus",
                            interface: "org.freedesktop.DBus",
                        };
                        let deadline = Instant::now() + Duration::from_secs(5);
                        let reply: Result<(u32,), _> = Bus(connection.clone().into()).call(
                            object,
                            "RequestName",
                            request,
                            deadline,
                        );
                        assert_eq!(reply, Ok((1,)));
                        ready.send(main_loop.clone()).unwrap();
                        main_loop.run();
                    })
                    .unwrap();
            });
            self.service = Some((started.recv().unwrap(), thread));
        }
    }

    impl Drop for PrivateBus {
        fn drop(&mut self) {
            if let Some((main_loop, thread)) = self.service.take() {
                main_loop.quit();
                let _ = thread.join();
            }
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }

    fn export(
        connection: &DBusConnection,
        interfaces: &'static [DBusInterfaceInfo],
        path: &str,
        handler: &Arc<Handler>,
    ) {
        for interface in interfaces {
            let handler = handler.clone();
            connection
                .register_object(path, interface)
                .method_call(
                    move |connection, _, path, _, method, arguments, invocation| {
                        let export_more = |path: &str| {
                            export(&connection, interfaces, path, &handler);
                        };
                        match handler(&export_more, path, method, &arguments) {
                            Ok(reply) => invocation.return_value(reply.as_ref()),
                            Err(message) => invocation
                                .return_dbus_error("org.freedesktop.DBus.Error.Failed", &message),
                        }
                    },
                )
                .build()
                .unwrap();
        }
    }

    fn connect(address: &str) -> DBusConnection {
        let connection = DBusConnection::for_address_sync(
            address,
            DBusConnectionFlags::AUTHENTICATION_CLIENT
                | DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
        .unwrap();
        connection.set_exit_on_close(false);
        connection
    }

    #[test]
    fn a_silent_bus_ends_at_the_deadline() {
        let folder = Folder::new("bus");
        let socket = folder.0.join("socket");
        let _silent = UnixListener::bind(&socket).unwrap();
        let address = format!("unix:path={}", socket.display());
        let deadline = Instant::now() + Duration::from_millis(200);
        let result = connect_until(deadline, move || Ok(connect(&address)));
        assert_eq!(result.err(), Some(WindowError::TimedOut));
        assert!(Instant::now() < deadline + Duration::from_secs(2));
    }
}
