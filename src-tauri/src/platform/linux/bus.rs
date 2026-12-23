use std::time::Duration;

use gtk::gio::{self, DBusCallFlags, DBusConnection, prelude::*};
use gtk::glib::{self, Variant};

use crate::platform::WindowError;

#[derive(Clone)]
pub struct Bus(DBusConnection);

impl Bus {
    pub fn session() -> Result<Self, WindowError> {
        let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
            .map_err(|_| WindowError::Unsupported)?;
        connection.set_exit_on_close(false);
        Ok(Self(connection))
    }

    /// The unique name of a running service. Never starts it.
    pub fn owner(&self, service: &str, limit: Duration) -> Result<String, WindowError> {
        let object = Object {
            owner: "org.freedesktop.DBus",
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
        };
        let arguments = Some((service,).to_variant());
        let (owner,) = self.call(object, "GetNameOwner", arguments, limit)?;
        Ok(owner)
    }

    pub fn call<R: glib::variant::FromVariant>(
        &self,
        object: Object,
        method: &str,
        arguments: Option<Variant>,
        limit: Duration,
    ) -> Result<R, WindowError> {
        let reply = self
            .0
            .call_sync(
                Some(object.owner),
                object.path,
                object.interface,
                method,
                arguments.as_ref(),
                None,
                DBusCallFlags::NO_AUTO_START,
                limit.as_millis().try_into().unwrap_or(i32::MAX),
                gio::Cancellable::NONE,
            )
            .map_err(|error| window_error(&error))?;
        reply.get().ok_or(WindowError::Unsupported)
    }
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
    use std::process::{Child, Command, Stdio};
    use std::sync::{Arc, mpsc};
    use std::thread::JoinHandle;

    use gtk::gio::{DBusConnectionFlags, DBusInterfaceInfo, DBusNodeInfo};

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
            Bus(connect(&self.address))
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
                        let limit = Duration::from_secs(5);
                        let reply: Result<(u32,), _> =
                            Bus(connection.clone()).call(object, "RequestName", request, limit);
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
}
