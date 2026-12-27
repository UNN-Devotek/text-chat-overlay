class TestTextChatBridgeState {
    static var checks = 0;
    static function check(value:Bool, label:String):Void { checks++; if (!value) throw label; }
    static function ready(data:Dynamic):Dynamic return {isTest:false, dataReady:true, data:data};
    // The flags are the ones of the game.
    static function party(names:Array<String>):Dynamic
        return {isTest:true, dataReady:false, data:{members:[for (name in names) {name:name}]}};
    static function nearby(names:Array<String>):Dynamic
        return {isTest:true, dataReady:false, data:{Markers:[for (name in names) {displayName:name}]}};
    static function map(names:Array<String>):Dynamic
        return ready({MarkerData:[for (name in names) {markerType:"PlayerRemote", text:name}]});
    static function teams(names:Array<String>):Dynamic
        return ready({publicTeams:[{members:[for (name in names) {playerName:name}]}]});
    static function menus(names:Array<String>):Dynamic
        return ready({menuStackA:[for (name in names) {menuName:name}]});

    /** One sample of the HUD, and what the mod writes then. */
    static function sample(state:TextChatBridgeState, menu:Dynamic, hud:Dynamic, account:String = "Player_A"):Dynamic {
        state.beginSample();
        state.menu(TextChatHudRosterReader.menu(menu));
        for (key in Reflect.fields(hud)) state.observe(new TextChatHudRosterReader().provider(key, Reflect.field(hud, key), account));
        return state.document(account, "");
    }
    static function list(document:Dynamic, key:String):String
        return Reflect.hasField(document, key) ? "[" + (Reflect.field(document, key):Array<String>).join(",") + "]" : "missing";
    static function first(hud:Dynamic, key:String):String
        return list(sample(new TextChatBridgeState(), menus([]), hud), key);

    static function silence():Void {
        var hud = {MapMenuData:map(["Player_B"]), PartyMenuList:party(["Player_C"])};
        var state = new TextChatBridgeState();
        check(sample(state, menus([]), hud) != null, "a world is written");
        for (menu in ([menus(["MainMenu"]), menus(["LoadingMenu"]), menus(["PauseMenu", "LoadingMenu"]), null,
                {isTest:true, dataReady:true, data:{menuStackA:[]}}, {isTest:false, dataReady:false, data:{menuStackA:[]}},
                ready({}), ready({menuStackA:[null, {menuName:"MainMenu"}]})]:Array<Dynamic>))
            check(sample(state, menu, hud) == null, "nothing is written outside a world or with an unreadable menu");
        check(sample(state, menus(["PauseMenu"]), hud) != null, "another menu does not end the world");
        check(sample(state, menus([]), hud, "") == null, "nothing is written without an own name");
        state.menu(TextChatHudRosterReader.menu(menus(["LoadingMenu"])));
        check(state.document("Player_A", "") == null, "a loading screen between two samples counts at once");
    }

    static function names():Void {
        var hud = {PlayerListData:ready([{displayName:"Player_C<Title>"}, {displayName:"Player_A", isLocal:true},
            {characterName:"player_a"}, {name:" Player_B|\n"}, {displayName:"Player_C"}, null])};
        check(first(hud, "server") == "[Player_B,Player_C]", "clean, unique names of other players");
        var own = {MapMenuData:ready({MarkerData:[{markerType:"PlayerLocal", text:"Player_A"},
            {markerType:"PlayerRemote", text:"Player_B"}, {markerType:"Workshop", text:"Place"}]}), PartyMenuList:party(["Player_A", "Player_C"])};
        var document = sample(new TextChatBridgeState(), menus([]), own, "");
        check(document.name == "Player_A" && list(document, "party") == "[Player_C]", "the map tells the own name while the account name is missing");
        check(sample(new TextChatBridgeState(), menus([]), own, "Player_D").name == "Player_D", "the account name comes first");
    }

    static function missingAndEmpty():Void {
        for (key in ["server", "party", "nearby"]) check(first({}, key) == "missing", "an unread list is left out");
        check(first({MapMenuData:map([])}, "server") == "[]", "an empty map");
        check(first({PartyMenuList:party([])}, "party") == "[]", "an empty party");
        check(first({TeamMarkers:nearby([])}, "nearby") == "[]", "nobody nearby");
        for (placeholder in ([null, {isTest:true, dataReady:false, data:{}}, {isTest:true, dataReady:false, data:null}]:Array<Dynamic>)) {
            check(first({PartyMenuList:placeholder}, "party") == "missing", "a placeholder is no empty party");
            check(first({TeamMarkers:placeholder}, "nearby") == "missing", "a placeholder is no empty nearby list");
        }
        for (provider in ([{isTest:true, dataReady:true, data:[]}, {isTest:false, dataReady:false, data:[]}, ready({length:1.5})]:Array<Dynamic>))
            check(first({PlayerListData:provider}, "server") == "missing", "an unready server list is left out");
        check(first({PublicTeamsData:ready({publicTeams:[{members:null}]})}, "server") == "missing", "unreadable teams are left out");
    }

    static function serverSources():Void {
        check(first({PublicTeamsData:teams(["Player_D"]), PlayerListData:ready([{name:"Player_C"}]), MapMenuData:map(["Player_B"])},
            "server") == "[Player_B]", "the map comes first");
        check(first({PublicTeamsData:teams(["Player_D"]), MapMenuData:map([])}, "server") == "[Player_D]",
            "public teams stand in for an empty map");
        check(first({PublicTeamsData:teams([]), MapMenuData:null}, "server") == "missing", "empty teams do not make an empty server");
        check(first({PartyMenuList:party(["Player_B"]), TeamMarkers:nearby(["Player_C"])}, "server") == "missing",
            "the party and the nearby players do not make a server list");
    }

    static function noMemory():Void {
        var state = new TextChatBridgeState();
        sample(state, menus([]), {MapMenuData:map(["Player_B"]), PartyMenuList:party(["Player_C"])});
        state.world = {id:"00000000000000A1", details:{worldType:1, worldRegion:2, isOwner:false}};
        state.wanted = true;
        var full:Dynamic = state.document("Player_A", "42");
        check(full.id == "42" && full.worldId == "00000000000000A1" && full.wanted == true, "the optional values");
        check(full.worldType == 1 && full.worldRegion == 2 && full.isOwner == false, "the world details");
        var next = sample(state, menus([]), {MapMenuData:map(["Player_D"])});
        check(haxe.Json.stringify(next) == '{"name":"Player_A","server":["Player_D"]}', "a sample keeps nothing of the one before");
        state.wanted = false;
        check(state.document("Player_A", "").wanted == false, "not wanted");
    }

    static function staleLists():Void {
        var hud = {MapMenuData:map(["Player_B"]), PartyMenuList:party(["Player_C"]), TeamMarkers:nearby(["Player_D"])};
        for (away in ["LoadingMenu", "MainMenu"]) {
            var state = new TextChatBridgeState();
            check(list(sample(state, menus([]), hud), "nearby") == "[Player_D]", "a first list counts");
            sample(state, menus([away]), hud);
            sample(state, menus(["LoadingMenu"]), hud);
            for (_ in 0...3) {
                var document = sample(state, menus([]), hud);
                var kept = away == "LoadingMenu";
                check(list(document, "nearby") == "missing" && list(document, "party") == (kept ? "[Player_C]" : "missing")
                    && list(document, "server") == (kept ? "[Player_B]" : "missing"),
                    "nearby waits for the game after a loading screen, and every list after the main menu");
            }
            state.published("MapMenuData");
            check(list(sample(state, menus([]), hud), "server") == "[Player_B]", "a published list counts again");
            state.published("PartyMenuList");
            check(list(sample(state, menus([]), hud), "nearby") == "missing", "another list does not end the wait");
            state.published("TeamMarkers");
            check(list(sample(state, menus([]), hud), "nearby") == "[Player_D]", "a publication ends the wait");
            sample(state, menus([away]), hud);
            state.published("TeamMarkers");
            sample(state, menus([away]), hud);
            check(list(sample(state, menus([]), hud), "nearby") == "[Player_D]", "a publication behind the loading screen counts");
        }
        var reloaded = new TextChatBridgeState();
        sample(reloaded, menus(["LoadingMenu"]), hud);
        check(list(sample(reloaded, menus([]), hud), "nearby") == "[Player_D]", "a HUD that starts behind a loading screen has no older list");
    }

    static function main():Void {
        silence();
        names();
        missingAndEmpty();
        serverSources();
        noMemory();
        staleLists();
        Sys.println("PASS TextChatBridgeState: " + checks + " checks");
    }
}
