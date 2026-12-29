use serde::Serialize;
use serde_json::Value;
use tauri::{
    Wry,
    ipc::{Channel, Invoke, InvokeBody, InvokeResolver, JavaScriptChannelId},
};

use super::{
    request::{Reply, Request, argument, generation},
    stream::Sink,
    types::{Code, Fault, Update},
};
use crate::app;

/// Tauri checks permissions first and calls this on the main thread. Generated async handlers run
/// on a thread pool, which can reorder gestures, drafts and slider edits.
pub fn handle(invoke: Invoke<Wry>) -> bool {
    let Invoke {
        message, resolver, ..
    } = invoke;
    let InvokeBody::Json(payload) = message.payload() else {
        resolver.reject(Fault::from(Code::Invalid));
        return true;
    };
    #[cfg(all(feature = "perf-probes", not(feature = "prod")))]
    if message.command() == "probe" {
        match argument(payload, "input").and_then(crate::diagnostics::performance::probe) {
            Ok(time) => resolver.resolve(time),
            Err(code) => resolver.reject(Fault::from(code)),
        }
        return true;
    }
    let request = generation(message.command(), payload)
        .and_then(|generation| Ok((generation, parse(&message, payload, &resolver)?)));
    match request {
        Ok((generation, Some(request))) => app::request(generation, request),
        Ok((_, None)) => return false,
        Err(code) => resolver.reject(Fault::from(code)),
    }
    true
}

fn parse(
    message: &tauri::ipc::InvokeMessage<Wry>,
    payload: &Value,
    resolver: &InvokeResolver<Wry>,
) -> Result<Option<Request>, Code> {
    macro_rules! request {
        ($variant:ident) => {
            Request::$variant(argument(payload, "input")?, reply(resolver))
        };
    }
    Ok(Some(match message.command() {
        "subscribe" => {
            let id: JavaScriptChannelId = argument(payload, "stream")?;
            Request::Subscribe(sink(id.channel_on(message.webview())), reply(resolver))
        }
        "account" => request!(Account),
        "bridge_mode" => request!(BridgeMode),
        "panel" => request!(Panel),
        "preferences" => request!(Preferences),
        "binding" => request!(Binding),
        "navigate" => request!(Navigate),
        "draft" => request!(Draft),
        "submit" => request!(Submit),
        "surface" => request!(Surface),
        "layout" => request!(Layout),
        "gesture" => request!(Gesture),
        "open_link" => request!(OpenLink),
        _ => return Ok(None),
    }))
}

fn sink(channel: Channel<Update>) -> Sink {
    Box::new(move |update| {
        #[cfg(all(feature = "perf-probes", not(feature = "prod")))]
        let update = {
            let mut update = update;
            crate::diagnostics::performance::receive(&mut update.body);
            update
        };
        if channel.send(update).is_err() {
            log::warn!("The page did not accept an update");
        }
    })
}

fn reply<T: Serialize + 'static>(resolver: &InvokeResolver<Wry>) -> Reply<T> {
    let resolver = resolver.clone();
    Reply::new(move |outcome| match outcome {
        Ok(value) => match serde_json::to_value(value) {
            Ok(value) => resolver.resolve(value),
            Err(_) => resolver.reject(Fault::from(Code::Native)),
        },
        Err(fault) => resolver.reject(fault),
    })
}
