class TestTextChatBridgeExport {
    static var count = 0;
    static function check(ok:Bool, label:String):Void { count++; if (!ok) throw label; }

    static function writes():Void {
        var now = 0.0;
        var duration = 0.0;
        var ok = true;
        var saved:Array<Dynamic> = [];
        var exporter = new TextChatBridgeExport(function() return now);
        var write = function(at:Float, name:String):Bool {
            var before = saved.length;
            now = at;
            exporter.write({name:"Player_A", server:[name]}, function(text) {
                saved.push(haxe.Json.parse(text)); now += duration; return ok;
            });
            return saved.length > before;
        };
        check(write(0, "Player_B") && saved[0].name == "Player_A" && saved[0].server[0] == "Player_B"
            && Math.abs(saved[0].time - Date.now().getTime()) < 60000, "one complete object with the time in milliseconds");
        var times = [for (step in 1...31) if (write(step * 2000, "Player_B")) step * 2000];
        check(times.join(",") == "10000,20000,30000,40000,50000,60000", "a write every 10 seconds without a change");
        check(!write(64999, "Player_C") && write(65000, "Player_C") && !write(69999, "Player_D") && write(70000, "Player_D"), "a change, five seconds after a write");
        duration = 700;
        check(write(75000, "Player_B") && !write(80699, "Player_C") && write(80700, "Player_C"), "the pause starts at the end of a write");
        duration = 0;
        ok = false;
        check(write(90000, "Player_B") && !write(94999, "Player_B") && write(95000, "Player_B"), "a failed write is repeated");
        ok = true;
        check(write(100000, "Player_B") && !write(105000, "Player_B"), "until it succeeds");
    }

    static function explains():Void {
        var now = 0.0;
        var saved:Array<String> = [];
        var exporter = new TextChatBridgeExport(function() return now);
        var explain = function(at:Float, reason:String):Void { now = at; exporter.explain(reason, function(text) { saved.push(text); return true; }); };
        explain(0, 'write: "Error"'); explain(6000, 'write: "Error"'); explain(6001, "other"); explain(6002, "third");
        check(saved.join("") == '{"error":"write: \\"Error\\""}{"error":"other"}', "each reason once, with a pause between two writes");
        now = 20000;
        exporter.write({name:"Player_A"}, function(_) return true);
        explain(40000, "late");
        check(saved.length == 2, "a reason never replaces a document");
    }

    static function size():Void {
        var names = [for (i in 0...50) {name:StringTools.rpad("Player_" + i, "界", 80)}];
        var state = new TextChatBridgeState();
        state.beginSample();
        state.menu(TextChatHudRosterReader.menu({dataReady:true, data:{menuStackA:[]}}));
        for (key in ["PlayerListData", "PartyMenuList", "TeamMarkers"]) {
            var data:Dynamic = key == "PlayerListData" ? names : key == "PartyMenuList" ? {members:names} : {Markers:names};
            state.observe(new TextChatHudRosterReader().provider(key, {dataReady:true, data:data}, "Player_A"));
        }
        state.world = {id:"00000000000000A1", details:{worldType:4294967295.0, worldRegion:4294967295.0, isOwner:false}};
        state.wanted = false;
        new TextChatBridgeExport(function() return 0).write(state.document(names[0].name, "42949672954294967295"), function(text) {
            var document:Dynamic = haxe.Json.parse(text);
            check(document.server.length == 48 && document.party.length == 48 && document.nearby.length == 48, "48 names per list");
            check(document.worldType == 4294967295.0 && document.worldRegion == 4294967295.0 && document.isOwner == false,
                "the world details are fields of the saved document");
            check(haxe.io.Bytes.ofString(text).length <= 32768, "the longest document fits the limit of the overlay");
            return true;
        });
    }

    static function boundedResponses():Void {
        var accepted = ' { "success" : true, "capabilities" : ["other", "zfe-storage-v1"], "extra":{"v":null} } ';
        var response:Dynamic = StringTools.rpad(accepted, " ", 262145);
        var acknowledgement:Dynamic = '{ "success":true, "status":"saved" }';
        var raw = {call:function(verb:String, _:String):Dynamic return verb == "getRuntimeInfo" ? response : acknowledgement};
        check(TextChatBridgeStorage.zfe(raw) == null, "oversized runtime response rejected before decoding");
        response = accepted;
        var api = TextChatBridgeStorage.zfe(raw);
        check(api != null && api.save("{}"), "formatted capability and save acknowledgement accepted");
        for (bad in ['{"success":true,"status":"saved"} trailing', '{"success":true,"status":"saved",}',
                '{"nested":{"success":true,"status":"saved"}}', '{"success":false,"status":"saved"}',
                '{"success":true,"status":"pending"}', StringTools.rpad(acknowledgement, " ", 262145)]) {
            acknowledgement = bad;
            check(!api.save("{}"), "malformed or nonterminal save acknowledgement rejected");
        }
        var deep = '"zfe-storage-v1"'; for (_ in 0...40) deep = '[' + deep + ']';
        response = '{"success":true,"capabilities":[' + deep + ']}';
        check(TextChatBridgeStorage.zfe(raw) == null, "deep runtime response fails closed");
    }

    static function accountIds():Void {
        check(TextChatIdentity.accountId({hi:305419896, lo:7}) == "3054198967", "halves joined without padding");
        check(TextChatIdentity.accountId({hi:-1, lo:4294967295.0}) == "42949672954294967295", "unsigned halves");
        for (bad in ([null, {}, {hi:1}, {hi:"1", lo:"2"}, {hi:0, lo:5}, {hi:1.5, lo:2}, {hi:1, lo:4294967296.0}]:Array<Dynamic>))
            check(TextChatIdentity.accountId(bad) == "", "incomplete account ID");
    }

    static function readBackoff():Void {
        check([for (failures in [1, 2, 3, 4, 5, 99]) TextChatBridgeRead.retryDelay(failures)].join(",") == "2000,4000,8000,16000,30000,30000",
            "repeated source exceptions back off within a fixed ceiling");
    }

    static function storage():Void {
        var name = "";
        var calls:Array<String> = [];
        var reply:Dynamic = null;
        var xscal = {version:{runtime:"xScal", value:"0.2.16"},
            modStorage:{save:function(key:String, _:String) { name = key; return true; }},
            call:function(verb:String):Dynamic { calls.push(verb); return verb == "Server.GetWorldId" ? reply : null; }};
        check(TextChatBridgeStorage.discover({__SFCodeObj:xscal}) == null && calls.length == 0, "an old xScal is not used and gets no ZFE call");
        xscal.version.value = "0.2.17";
        var api = TextChatBridgeStorage.discover({__SFCodeObj:xscal});
        check(api.save("{}") && name == "textchatbridge", "named xScal storage");
        var state = new TextChatBridgeState();
        var document = function(fields:String):Dynamic {
            reply = '{"inWorld":true,"worldId":"00AB54A98CEB1F0A"' + fields + '}';
            state.beginSample();
            state.menu(TextChatHudRosterReader.menu({dataReady:true, data:{menuStackA:[]}}));
            state.world = api.world();
            return state.document("Player_A", "");
        };
        var full = document(',"worldType":1,"region":9,"worldRegion":2,"isOwner":false');
        check(full.worldId == "00AB54A98CEB1F0A" && full.worldType == 1 && full.worldRegion == 2 && full.isOwner == false
            && !Reflect.hasField(full, "region") && calls.length == 1, "world details from one reply");
        var owned = document(',"worldType":0,"worldRegion":4294967295,"isOwner":true');
        check(owned.worldType == 0 && owned.worldRegion == 4294967295.0 && owned.isOwner == true, "unsigned world codes");
        for (fields in ["", ',"worldType":null,"worldRegion":null,"isOwner":null', ',"worldType":1,"worldRegion":2',
                ',"worldType":1,"region":2,"isOwner":true', ',"worldType":-1,"worldRegion":2,"isOwner":false',
                ',"worldType":1,"worldRegion":1.5,"isOwner":true', ',"worldType":"1","worldRegion":2,"isOwner":true',
                ',"worldType":1,"worldRegion":2,"isOwner":0']) {
            var doc = document(fields);
            check(doc.worldId == "00AB54A98CEB1F0A" && !Reflect.hasField(doc, "worldType") && !Reflect.hasField(doc, "worldRegion")
                && !Reflect.hasField(doc, "isOwner"), "only the ID without complete world details");
        }
        for (unknown in ([null, '{"inWorld":false,"worldId":"0000000000000000"}', '{"inWorld":true,"worldId":7}', '{"inWorld":true}',
                '{"inWorld":true,"worldId":"A1","worldType":1,"worldRegion":2,"isOwner":true}']:Array<Dynamic>)) {
            reply = unknown;
            check(api.world() == null, "no world ID");
        }
        var written = 0;
        var zfe = {call:function(verb:String, value:String) {
            if (verb == "getRuntimeInfo") return '{"success":true,"capabilities":["zfe-storage-v1"]}';
            var request:Dynamic = haxe.Json.parse(value);
            check(verb == "writeStorage" && request.vendor == "TextChatServerBridge" && request.path == "state.json", "ZFE scope");
            written++;
            return '{"success":true,"status":"saved"}';
        }};
        for (key in ["__ZFE", "ZFECodeObj", "__SFCodeObj", "BRG_OBJ"]) {
            var scope = {parent:{}};
            Reflect.setField(scope.parent, key, zfe);
            api = TextChatBridgeStorage.discover(scope);
            check(api.save("{}") && api.world() == null, "ZFE as " + key);
        }
        name = "";
        check(TextChatBridgeStorage.discover({__ZFE:zfe, parent:{__SFCodeObj:xscal}}).save("{}") && name == "textchatbridge" && written == 4,
            "xScal is used when both extenders are present");
        check(TextChatBridgeStorage.discover({}) == null, "no extender");
    }

    static function main():Void {
        writes();
        explains();
        size();
        boundedResponses();
        accountIds();
        readBackoff();
        storage();
        Sys.println("PASS TextChatBridgeExport: " + count + " checks");
    }
}
