class TestTextChatBridgeExport {
    static var count = 0;
    static function check(ok:Bool, label:String):Void { count++; if (!ok) throw label; }
    static function inWorld(name:String):TextChatBridgeState {
        var state = new TextChatBridgeState(function() return name);
        state.menu(TextChatHudRosterReader.menu({dataReady:true,isTest:false,data:{menuStackA:[]}}));
        return state;
    }

    static function quietWorld():Void {
        for (provider in ["xscal", "zfe"]) {
            var state = inWorld("world-quiet");
            var observation = new TextChatHudRosterReader.TextChatRosterObservation("PlayerListData", 1000, "");
            observation.names = ["Peer"]; observation.revision = 1;
            state.observe(observation); state.settle(1000);
            var exporter = new TextChatBridgeExport("movie-quiet", "prod");
            var documents:Array<Dynamic> = [];
            var times:Array<Float> = [];
            var now = 1000.0;
            var save = function(text:String):Bool { documents.push(haxe.Json.parse(text)); times.push(now); return true; };
            exporter.update(now, state, "Self", "42", provider, save);
            observation.at = 3000; observation.revision++;
            state.observe(observation);
            var inWorldMenu = TextChatHudRosterReader.menu({dataReady:true,isTest:false,data:{menuStackA:[]}});
            for (step in 0...241) {
                now = 3000 + step * 500;
                if (step % 4 == 0) {
                    state.menu(inWorldMenu); state.observe(observation);
                    state.settle(now); exporter.update(now, state, "Self", "42", provider, save);
                }
                else exporter.heartbeat(now, provider, save);
            }
            var last = documents[documents.length - 1];
            check(times[times.length - 1] >= 118000 && last.state == "active" && last.server[0] == "Peer"
                && last.worldGeneration == "world-quiet", "a quiet world keeps exporting its published roster as active");
            var observations = 0;
            for (index in 2...documents.length) {
                check(documents[index].state == "active" && documents[index].observationAgeMs < 18000
                    && documents[index].observationSequence >= documents[index - 1].observationSequence,
                    "every quiet-world export stays active with a true age well inside the window");
                if (documents[index].observationSequence > documents[index - 1].observationSequence) observations++;
                if (provider == "xscal" && index > 2) check(times[index] - times[index - 1] >= 5000,
                    "continuation does not raise the xScal write rate");
            }
            check(observations >= 8 && observations <= 10, "a quiet world publishes a new observation about every 12 seconds");
            check(documents.length <= (provider == "xscal" ? 26 : 36), "continuation adds at most one write per observation");
            state.menu(TextChatHudRosterReader.menu({dataReady:true,isTest:false,data:{menuStackA:[{menuName:"LoadingMenu"}]}}));
            var count = documents.length;
            for (step in 1...81) {
                now = 123000 + step * 500;
                if (step % 4 == 0) { state.settle(now); exporter.update(now, state, "Self", "42", provider, save); }
                else exporter.heartbeat(now, provider, save);
            }
            check(documents[documents.length - 1].state == "inactive",
                "continuation never carries a roster through a long loading screen");
            for (index in count...documents.length) if (documents[index].state == "holding")
                check(documents[index].observationSequence == documents[index - 1].observationSequence,
                    "a holding export never introduces an observation sequence");
        }
    }
    static function boundedResponses():Void {
        var accepted = ' { "success" : true, "capabilities" : ["other", "zfe-storage-v1"], "extra":{"v":null} } ';
        var response:Dynamic = StringTools.rpad(accepted, " ", 262145);
        var acknowledgement:Dynamic = '{ "success":true, "status":"saved" }';
        var raw = {call:function(verb:String, _:String):Dynamic return verb == "getRuntimeInfo" ? response : acknowledgement};
        check(TextChatBridgeStorage.zfe(raw, "dev") == null, "oversized runtime response rejected before decoding");
        response = accepted;
        var api = TextChatBridgeStorage.zfe(raw, "dev");
        check(api != null && api.save("{}"), "formatted capability and save acknowledgement accepted");
        for (bad in ['{"success":true,"status":"saved"} trailing', '{"success":true,"status":"saved",}',
                '{"nested":{"success":true,"status":"saved"}}', '{"success":false,"status":"saved"}',
                '{"success":true,"status":"pending"}', StringTools.rpad(acknowledgement, " ", 262145)]) {
            acknowledgement = bad;
            check(!api.save("{}"), "malformed or nonterminal save acknowledgement rejected");
        }
        var deep = '"zfe-storage-v1"'; for (_ in 0...40) deep = '[' + deep + ']';
        response = '{"success":true,"capabilities":[' + deep + ']}';
        check(TextChatBridgeStorage.zfe(raw, "dev") == null, "deep runtime response fails closed");
    }

    static function put(state:TextChatBridgeState, key:String, names:Array<String>, at:Int):Void {
        var row = new TextChatHudRosterReader.TextChatRosterObservation(key, at);
        row.names = names;
        row.revision = at + 1;
        state.observe(row);
    }

    static function lists(provider:String):Void {
        var state = inWorld("world");
        var writer = new TextChatBridgeExport("movie", "dev");
        var doc:Dynamic = null;
        var ok = true;
        var save = function(text:String):Bool {
            check(text.indexOf("null") < 0, "no null in the document");
            doc = haxe.Json.parse(text);
            return ok;
        };
        var update = function(now:Int) return writer.update(now, state, "Player_A", "42", provider, save);
        put(state, "PartyMenuList", [], 100);
        put(state, "PlayerListData", ["Player_A", "Player_B"], 1000);
        state.settle(1000);
        check(update(1000) && doc.party.length == 0 && doc.nearby == null && doc.server.join("") == "Player_B"
            && doc.observationAgeMs == 900, "oldest list, self exclusion and empty versus missing");
        var fields = Reflect.fields(doc);
        fields.sort(Reflect.compare);
        check(fields.join(",") == "build,environment,observationAgeMs,observationSequence,ownId,ownName,party,provider,schemaVersion,sequence,server,sessionId,state,wanted,worldGeneration,worldId"
            && doc.schemaVersion == 2 && doc.build == "1.0.0" && doc.observationSequence == 1
            && doc.ownId == "42", "schema");
        put(state, "TeamMarkers", ["Player_C"], 2000);
        check(update(2000) && doc.nearby[0] == "Player_C" && doc.observationAgeMs == 1900,
            "nearby becomes available at once without renewing party");
        put(state, "TeamMarkers", ["Player_D"], 3000);
        check(!update(3000) && !writer.heartbeat(6999, provider, save), "a nearby change coalesces");
        check(writer.heartbeat(7000, provider, save) && doc.nearby[0] == "Player_D", "a coalesced nearby change follows");
        for (key in ["PlayerListData", "PartyMenuList", "TeamMarkers"]) state.readProblem(key);
        check(!update(8000) && writer.heartbeat(12000, provider, save) && doc.state == "active" && doc.server.length == 1
            && doc.party != null && doc.nearby != null, "failed reads keep the evidence until its deadline");
        put(state, "PlayerListData", ["Player_B"], 13000);
        check(!update(13000), "unchanged roster coalesces");
        state.menu(TextChatHudRosterReader.menu({dataReady:true,data:{menuStackA:[{menuName:"LoadingMenu"}]}}));
        ok = false;
        check(update(14000) && doc.state == "active" && !writer.lastSuccess, "failed pinned save");
        ok = true;
        check(update(15000) && doc.state == "active" && doc.observationAgeMs == 14900, "retry pinned observation");
        var pinned = doc.observationSequence;
        check(writer.heartbeat(16000, provider, save) && doc.state == "holding"
            && doc.observationSequence == pinned && doc.observationAgeMs == 15900, "hold only after publication");
        check(writer.heartbeat(24100, provider, save) && doc.state == "active" && doc.party == null
            && doc.nearby != null && doc.observationSequence == pinned + 1, "an old party leaves the pinned observation");
        check(writer.heartbeat(25100, provider, save) && doc.state == "holding" && doc.server.length == 1,
            "an old party does not end holding");
        state.menu(TextChatHudRosterReader.menu({dataReady:true,data:{menuStackA:[{menuName:"MainMenu"}]}}));
        check(update(26100) && doc.state == "inactive" && !Reflect.hasField(doc, "server") && !Reflect.hasField(doc, "party")
            && !Reflect.hasField(doc, "nearby") && doc.ownId == "", "menu");
    }

    static function accountIds():Void {
        check(TextChatIdentity.accountId({hi:305419896, lo:7}) == "3054198967", "halves joined without padding");
        check(TextChatIdentity.accountId({hi:-1, lo:4294967295.0}) == "42949672954294967295", "unsigned halves");
        for (bad in ([null, {}, {hi:1}, {hi:"1", lo:"2"}, {hi:0, lo:5}, {hi:1.5, lo:2}, {hi:1, lo:4294967296.0}]:Array<Dynamic>))
            check(TextChatIdentity.accountId(bad) == "", "incomplete account ID");
        var state = inWorld("late-id");
        put(state, "PlayerListData", ["Player_B"], 1000);
        state.settle(1000);
        var writer = new TextChatBridgeExport("movie", "dev");
        var doc:Dynamic = null;
        var save = function(text:String):Bool { doc = haxe.Json.parse(text); return true; };
        writer.update(1000, state, "Player_A", "", "xscal", save);
        var first = doc.observationSequence;
        check(writer.update(2000, state, "Player_A", "42", "xscal", save) && doc.ownId == "42"
            && doc.observationSequence == first + 1, "a late account ID is a new observation");
        check(doc.worldId == "" && doc.wanted == false, "unknown world ID");
        state.worldId = "00AB54A98CEB1F0A"; state.wanted = true;
        check(writer.update(3000, state, "Player_A", "42", "xscal", save) && doc.worldId == "00AB54A98CEB1F0A" && doc.wanted == true
            && doc.observationSequence == first + 2, "a new world ID is a new observation");
        state.menu(TextChatHudRosterReader.menu({dataReady:true,data:{menuStackA:[{menuName:"MainMenu"}]}}));
        check(writer.update(4000, state, "Player_A", "42", "xscal", save) && doc.worldId == "" && doc.wanted == false, "no world ID in the main menu");
    }

    static function expiry():Void {
        var state = inWorld("expiry");
        var completed = 11000.0;
        var writer = new TextChatBridgeExport("movie", "dev", function() return completed);
        var doc:Dynamic = null;
        var save = function(text:String):Bool { doc = haxe.Json.parse(text); return true; };
        put(state, "PartyMenuList", ["Player_B"], 0);
        put(state, "TeamMarkers", ["Player_C"], 5000);
        put(state, "PlayerListData", [], 10000);
        state.settle(10000);
        writer.update(10000, state, "Player_A", "42", "xscal", save);
        put(state, "PartyMenuList", ["Player_D"], 11000);
        check(!writer.update(11999, state, "Player_A", "42", "xscal", save), "budget starts at completion");
        check(writer.heartbeat(12000, "xscal", save) && doc.party[0] == "Player_D", "party change is urgent");
        check(writer.heartbeat(29000, "xscal", save) && doc.nearby == null && doc.party.length == 1
            && doc.server.length == 0 && doc.observationAgeMs == 19000, "side lists leave before the document expires");
        check(writer.heartbeat(35000, "xscal", save) && doc.party == null && doc.state == "active"
            && doc.observationAgeMs == 25000, "a side list never expires the server list");
        check(writer.heartbeat(40000, "xscal", save) && doc.state == "inactive", "server expires at its own deadline");
    }

    static function confirmation():Void {
        var state = inWorld("rebuilt");
        put(state, "PlayerListData", ["Player_B"], 1000);
        state.settle(1000);
        var writer = new TextChatBridgeExport("movie", "dev");
        var ok = false;
        var save = function(_:String):Bool return ok;
        check(writer.update(1000, state, "Player_A", "42", "xscal", save), "first write fails");
        ok = true;
        check(writer.heartbeat(2000, "xscal", save) && !writer.heartbeat(2500, "xscal", save)
            && writer.heartbeat(3000, "xscal", save), "a rebuilt HUD confirms itself inside the handoff");
        check(!writer.heartbeat(7999, "xscal", save) && writer.heartbeat(8000, "xscal", save), "later writes coalesce");
    }

    static function size():Void {
        var large = [for (i in 0...24) StringTools.rpad("Player_" + i, "界", 64)];
        large.sort(Reflect.compare);
        for (full in [false, true]) {
            var state = inWorld("size");
            put(state, "PlayerListData", large, 3000);
            put(state, "PartyMenuList", full ? large : ["Player_B"], 2000);
            put(state, "TeamMarkers", large, 1000);
            var writer = new TextChatBridgeExport("movie", "dev");
            writer.update(3000, state, "Player_A", "42", "zfe", function(text) {
                var doc:Dynamic = haxe.Json.parse(text);
                check(haxe.io.Bytes.ofString(text).length <= 8192 && doc.server.length == 24
                    && doc.nearby == null && (doc.party == null) == full
                    && doc.observationAgeMs == (full ? 0 : 1000), "UTF-8 overflow order and age");
                return true;
            });
        }
    }

    static function storage():Void {
        for (channel in ["dev", "prod"]) {
            var name = "";
            var root = {version:{runtime:"xScal", value:"0.2.16"}, modStorage:{
                load:function() {}, save:function(key:String, text:String) { name = key; return true; }}};
            check(TextChatBridgeStorage.xscal(root, channel) == null, "no legacy storage");
            root.version.value = "0.2.17";
            var api = TextChatBridgeStorage.xscal(root, channel);
            check(api.save("{}") && name == "textchatserverbridge-" + channel, "named xScal storage");
            var reply:Dynamic = '{"inWorld":true,"worldId":"00AB54A98CEB1F0A"}';
            Reflect.setField(root, "call", function(verb:String):Dynamic return verb == "Server.GetWorldId" ? reply : null);
            check(api.worldId() == "00AB54A98CEB1F0A", "world ID of the extender");
            for (unknown in ([null, '{"inWorld":false,"worldId":"0000000000000000"}', '{"inWorld":true,"worldId":7}', '{"inWorld":true}']:Array<Dynamic>)) {
                reply = unknown;
                check(api.worldId() == "", "no world ID");
            }
            var zfe = {call:function(verb:String, value:String) {
                if (verb == "getRuntimeInfo") return '{"success":true,"capabilities":["zfe-storage-v1"]}';
                var request:Dynamic = haxe.Json.parse(value);
                check(verb == "writeStorage" && request.vendor == "TextChatServerBridge"
                    && request.path == channel + "-state.json", "ZFE scope");
                return '{"success":true,"status":"saved"}';
            }};
            check(TextChatBridgeStorage.zfe(zfe, channel).save("{}"), "ZFE write");
            check(TextChatBridgeStorage.discover({__SFCodeObj:root, __ZFE:zfe}, channel) == null, "conflict");
        }
    }

    static function main():Void {
        storage();
        boundedResponses();
        quietWorld();
        for (provider in ["xscal", "zfe"]) lists(provider);
        accountIds();
        expiry();
        confirmation();
        size();
        Sys.println("PASS TextChatBridgeExport: " + count + " checks");
    }
}
