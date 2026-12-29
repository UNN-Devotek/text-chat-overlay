use super::wire::*;
use crate::{
    account::Credential,
    ids::{Channel, PlayerId},
};
use secrecy::ExposeSecret;
use serde_json::{Value, json};
use std::time::Duration;

pub(super) fn encode(frame: &ClientFrame) -> String {
    let value = match frame {
        ClientFrame::Auth {
            credential,
            last_msg_got,
        } => {
            let mut auth = json!({
                "type": "auth",
                "id": credential.id.to_string(),
                "token": credential.token.expose_secret()
            });
            if let Some(name) = &credential.name {
                auth["name"] = json!(name);
            }
            if let Some(cursor) = last_msg_got {
                auth["lastMsgGot"] = json!(cursor);
            }
            auth
        }
        ClientFrame::SignIn {
            code,
            code_verifier,
        } => json!({
            "type": "signIn",
            "code": code.expose_secret(),
            "code_verifier": code_verifier.expose_secret()
        }),
        ClientFrame::Message { message, players } => {
            let mut frame = json!({
                "type": "message",
                "channel": message.channel,
                "message": message.message,
                "whisperTarget": message.whisper_target
            });
            match message.channel {
                Channel::Local => frame["nearbyPlayers"] = json!(players),
                Channel::Party => frame["partyMembers"] = json!(players),
                _ => {}
            }
            frame
        }
        ClientFrame::JoinServer(world) => {
            let mut frame = json!({"type": "joinServer", "serverId": world.id});
            if let Some(details) = world.details {
                frame["worldType"] = json!(details.world_type);
                frame["worldRegion"] = json!(details.world_region);
                frame["isOwner"] = json!(details.is_owner);
            }
            frame
        }
        ClientFrame::ServerList { wanted, players } => json!({
            "type": "serverList",
            "isWanted": wanted,
            "players": players
        }),
    };
    value.to_string()
}

fn integer(v: &Value) -> Option<i64> {
    if v.is_f64() {
        let n = v.as_f64()?;
        // Larger decimal literals can round to a different player or timestamp.
        return (n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0).then_some(n as i64);
    }
    v.as_i64()
}

fn milliseconds(v: &Value) -> Option<Duration> {
    integer(v)?.try_into().ok().map(Duration::from_millis)
}

fn channel(v: &Value) -> Option<Channel> {
    Channel::try_from(u8::try_from(integer(v)?).ok()?).ok()
}

fn optional(v: &Value) -> Option<Option<String>> {
    match v {
        Value::Null => Some(None),
        Value::String(s) if s.is_empty() => Some(None),
        Value::String(s) => Some(Some(s.clone())),
        _ => None,
    }
}

fn either<'a>(frame: &'a Value, [first, second]: [&str; 2]) -> &'a Value {
    match &frame[first] {
        Value::Null => &frame[second],
        value => value,
    }
}

/// Bytes of all texts of a row, far above every channel limit. Parsing time grows with the square.
const MAX_ROW: usize = 65_536;

fn row(v: &Value) -> Option<IncomingMessage> {
    // Playback rows of the live relay have no type.
    if v.get("type").is_some_and(|kind| kind != "message") {
        return None;
    }
    let tag_color = &v["tagColor"];
    // The live relay sends the misspelled name, the in-game mod reads the correct one.
    let whisper_target = either(v, ["whisperTarget", "whipserTarget"]);
    let texts = [
        &v["sender"],
        &v["message"],
        &v["tag"],
        tag_color,
        &v["color"],
        &v["msgColor"],
        whisper_target,
    ];
    if texts
        .iter()
        .filter_map(|text| text.as_str())
        .map(str::len)
        .sum::<usize>()
        > MAX_ROW
    {
        return None;
    }
    let channel = channel(&v["channel"])?;
    Some(IncomingMessage {
        timestamp: integer(&v["timestamp"])?,
        channel,
        sender: v["sender"].as_str()?.into(),
        message: v["message"].as_str()?.into(),
        tag: optional(&v["tag"])?,
        tag_color: optional(tag_color)?,
        color: optional(&v["color"])?,
        msg_color: optional(&v["msgColor"])?,
        whisper_target: if channel == Channel::Dm {
            optional(whisper_target)?
        } else {
            None
        },
        has_mention: match &v["hasMention"] {
            Value::Null => false,
            flag => flag.as_bool()?,
        },
    })
}

pub(super) fn decode(text: &str) -> Option<ServerFrame> {
    let v: Value = serde_json::from_str(text).ok()?;
    Some(match v["type"].as_str()? {
        "connected" => ServerFrame::Connected {
            playback: v["oldMsgs"].as_array()?.iter().filter_map(row).collect(),
            moderator: v["isMod"] == true,
        },
        "message" => ServerFrame::Message(row(&v)?),
        "config" => ServerFrame::Config(PlayerListSchedule {
            period: milliseconds(&v["playerListPeriodMs"]),
            jitter: milliseconds(&v["playerListJitterMs"]),
        }),
        "authError" => ServerFrame::AuthError(match v["code"].as_str()? {
            "invalid" => AuthErrorCode::Invalid,
            "expired" => AuthErrorCode::Expired,
            _ => AuthErrorCode::Other,
        }),
        "error" => ServerFrame::Error(match v["code"].as_str()? {
            "unsupportedMessage" | "unsupported" => ErrorCode::Unsupported,
            _ => ErrorCode::Other,
        }),
        kind @ ("newAuthToken" | "signedIn") => {
            let token = v["token"].as_str()?;
            let expires_ms = integer(either(&v, ["expiresAt", "expires_at"]))?;
            if token.is_empty() || expires_ms < 0 {
                return None;
            }
            if kind == "signedIn" {
                ServerFrame::SignedIn(Credential {
                    id: PlayerId(integer(&v["id"])?.try_into().ok()?),
                    name: None,
                    token: token.into(),
                    expires_ms,
                })
            } else {
                ServerFrame::NewAuthToken {
                    token: token.into(),
                    expires_ms,
                }
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playback_validates_siblings_independently() {
        let valid =
            json!({"type":"message","timestamp":-1.0,"sender":"","message":"a","channel":2});
        let mut rows = vec![valid.clone()];
        for (key, value) in [
            ("channel", json!(9)),
            ("timestamp", json!("2")),
            ("timestamp", json!(1.5)),
            ("hasMention", json!("true")),
            ("type", json!("future")),
            ("sender", json!(false)),
        ] {
            let mut bad = valid.clone();
            bad[key] = value;
            rows.push(bad);
        }
        rows.push(valid.clone());
        let Some(ServerFrame::Connected { playback, .. }) =
            decode(&json!({"type":"connected","oldMsgs":rows}).to_string())
        else {
            panic!()
        };
        assert_eq!(playback.len(), 2);
        assert!(!playback[0].has_mention);
        for (length, accepted) in [(MAX_ROW, true), (MAX_ROW + 1, false)] {
            let mut long = valid.clone();
            long["message"] = "x".repeat(length).into();
            assert_eq!(decode(&long.to_string()).is_some(), accepted);
        }
        for invalid in ["{", "[]", r#"{"type":"connected"}"#, r#"{"type":"future"}"#] {
            assert!(decode(invalid).is_none());
        }
    }
    #[test]
    fn only_a_true_flag_makes_a_moderator() {
        let flags = [json!(true), json!(false), json!("true"), Value::Null];
        for (flag, expected) in flags.into_iter().zip([true, false, false, false]) {
            let frame = json!({"type": "connected", "oldMsgs": [], "isMod": flag});
            assert!(matches!(
                decode(&frame.to_string()),
                Some(ServerFrame::Connected { moderator, .. }) if moderator == expected
            ));
        }
        assert!(matches!(
            decode(r#"{"type":"connected","oldMsgs":[]}"#),
            Some(ServerFrame::Connected {
                moderator: false,
                ..
            })
        ));
    }
    #[test]
    fn rows_of_the_live_relay_are_accepted() {
        for target in ["whisperTarget", "whipserTarget"] {
            let row = json!({
                "timestamp": 1.0, "tag": "", "tagColor": "", "color": "#ffffff",
                "msgColor": "#ff0000", "sender": "PlayerB",
                "channel": 8, "message": "Hi", "old": false, target: "PlayerA", "hasMention": true
            });
            let Some(ServerFrame::Connected { playback, .. }) =
                decode(&json!({"type": "connected", "oldMsgs": [row]}).to_string())
            else {
                panic!()
            };
            let row = &playback[0];
            assert_eq!((&row.tag, &row.tag_color), (&None, &None));
            assert_eq!(row.msg_color.as_deref(), Some("#ff0000"));
            assert_eq!(row.whisper_target.as_deref(), Some("PlayerA"));
            assert!(row.has_mention);
        }
        let fallback = json!({
            "type": "message", "timestamp": 1, "sender": "PlayerB", "channel": 8,
            "message": "Hi", "whisperTarget": null, "whipserTarget": "PlayerA"
        });
        assert!(matches!(
            decode(&fallback.to_string()),
            Some(ServerFrame::Message(row)) if row.whisper_target.as_deref() == Some("PlayerA")
        ));
    }
    #[test]
    fn game_frames_use_the_names_of_the_relay() {
        let encoded = |frame| serde_json::from_str::<Value>(&encode(&frame)).unwrap();
        let join = ClientFrame::JoinServer(World {
            id: u64::MAX,
            details: None,
        });
        assert_eq!(
            encode(&join),
            r#"{"serverId":18446744073709551615,"type":"joinServer"}"#
        );
        let join = ClientFrame::JoinServer(World {
            id: 42,
            details: Some(WorldDetails {
                world_type: 0,
                world_region: u32::MAX,
                is_owner: false,
            }),
        });
        assert_eq!(
            encoded(join),
            json!({"type": "joinServer", "serverId": 42, "worldType": 0,
                "worldRegion": u32::MAX, "isOwner": false})
        );
        let list = ClientFrame::ServerList {
            wanted: true,
            players: vec!["PlayerB".into()],
        };
        assert_eq!(
            encoded(list),
            json!({"type": "serverList", "isWanted": true, "players": ["PlayerB"]})
        );
        for (channel, key) in [
            (Channel::Local, Some("nearbyPlayers")),
            (Channel::Party, Some("partyMembers")),
            (Channel::Server, None),
        ] {
            let frame = encoded(ClientFrame::Message {
                message: OutgoingMessage {
                    channel,
                    message: "Hi".into(),
                    whisper_target: None,
                },
                players: vec!["PlayerB".into()],
            });
            assert_eq!(
                frame.as_object().unwrap().len(),
                4 + usize::from(key.is_some())
            );
            assert!(key.is_none_or(|key| frame[key] == json!(["PlayerB"])));
        }
    }
    #[test]
    fn a_schedule_ignores_null_and_negative_values() {
        let Some(ServerFrame::Config(schedule)) =
            decode(r#"{"type":"config","playerListPeriodMs":90000.0,"playerListJitterMs":-1}"#)
        else {
            panic!()
        };
        assert_eq!(schedule.period, Some(Duration::from_secs(90)));
        assert_eq!(schedule.jitter, None);
        assert!(matches!(
            decode(r#"{"type":"config"}"#),
            Some(ServerFrame::Config(schedule)) if schedule == PlayerListSchedule::default()
        ));
    }
    #[test]
    fn secrets_stay_out_of_debug_and_expiry_stays_off_wire() {
        let Some(ServerFrame::SignedIn(credential)) =
            decode(r#"{"type":"signedIn","token":"synthetic","expires_at":0,"id":42}"#)
        else {
            panic!()
        };
        let auth = ClientFrame::Auth {
            credential: Credential {
                name: Some("PlayerA".into()),
                ..credential
            },
            last_msg_got: None,
        };
        assert!(!format!("{auth:?}").contains("synthetic"));
        let v: Value = serde_json::from_str(&encode(&auth)).unwrap();
        assert_eq!((&v["id"], &v["name"]), (&json!("42"), &json!("PlayerA")));
        assert_eq!(v.as_object().unwrap().len(), 4);
        for key in ["expiresAt", "expires_at"] {
            let renewal = |expiry: u64| {
                decode(&json!({"type": "newAuthToken", "token": "x", key: expiry}).to_string())
            };
            assert!(renewal(1).is_some());
            assert!(renewal(9_223_372_036_854_775_808).is_none());
        }
        assert!(
            decode(r#"{"type":"newAuthToken","token":"x","expiresAt":null,"expires_at":1}"#)
                .is_some()
        );
    }
}
