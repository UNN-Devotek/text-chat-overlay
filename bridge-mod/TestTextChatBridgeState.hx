class TestTextChatBridgeState {
    static var checks = 0;
    static function check(value:Bool, label:String):Void { checks++; if (!value) throw label; }
    static function ready(data:Dynamic):Dynamic { return {isTest:false, dataReady:true, data:data}; }
    // The flags are the ones of the game.
    static function side(key:String, rows:Dynamic):Dynamic {
        var data:Dynamic = key == "TeamMarkers" ? {Markers:rows} : {members:rows};
        return {isTest:true, dataReady:false, data:data};
    }
    static var readers:Array<{state:TextChatBridgeState, reader:TextChatHudRosterReader}> = [];
    static function menu(state:TextChatBridgeState, provider:Dynamic):Void {
        state.menu(TextChatHudRosterReader.menu(provider));
    }
    static function observe(state:TextChatBridgeState, key:String, provider:Dynamic, local:String, at:Float, pushed:Bool = false):Void {
        var reader = null;
        for (entry in readers) if (entry.state == state) reader = entry.reader;
        if (reader == null) { reader = new TextChatHudRosterReader(); readers.push({state:state, reader:reader}); }
        if (state.rosterGate() == "") state.observe(reader.provider(key, provider, local, at, pushed));
        else {
            if (pushed) reader.missed(key);
            state.observe(new TextChatHudRosterReader.TextChatRosterObservation(key, at, state.rosterGate()));
        }
    }
    static function evidenceAt(state:TextChatBridgeState, now:Float):Float {
        var list = state.list(state.rosterSource(now), now, "Self");
        return list == null ? -60000 : list.at;
    }
    static function main():Void {
        var aliases = new TextChatBridgeState(function() return "alias-world");
        menu(aliases, ready({menuStackA:[]}));
        observe(aliases, "PlayerListData", ready([
            {isLocalPlayer:true,displayName:"CharacterLabel"}, {displayName:"PrivatePeer"}
        ]), "AccountLabel", 1000, true);
        aliases.settle(1000);
        check(aliases.ownName(1000, "AccountLabel") == "AccountLabel", "the account name wins over a roster label");
        check(aliases.ownName(1000, "") == "CharacterLabel", "the roster label fills in for a missing account name");
        check(TextChatBridgeRead.retryDelay(1) == 2000 && TextChatBridgeRead.retryDelay(2) == 4000
            && TextChatBridgeRead.retryDelay(5) == 30000 && TextChatBridgeRead.retryDelay(99) == 30000,
            "repeated source exceptions back off within a fixed ceiling");
        var nonce = 0;
        var state = new TextChatBridgeState(function() return "nonce-" + ++nonce);
        menu(state, {data:{menuStackA:[]}, isTest:true, dataReady:true});
        observe(state, "PlayerListData", ready([]), "Self", 0);
        check(!state.fresh(0), "test provider is not world evidence");
        menu(state, ready({menuStackA:[]}));
        observe(state, "PlayerListData", {data:[], dataReady:false}, "Self", 0);
        check(!state.fresh(0), "unready arrays cannot seed rooms");
        var data = [{displayName:"Other<title>"}, {displayName:"Self", isLocal:true}, {displayName:"Other<title>"}];
        observe(state, "PlayerListData", ready(data), "Self", 10);
        state.settle(10);
        check(state.fresh(10) && state.names(10).join("|") == "Other", "roster normalized and bounded to unique peers");
        menu(state, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
        check(state.inWorld && state.session.requestId == "nonce-1",
            "same-server loading must retain the confirmed room and nonce");
        menu(state, ready({menuStackA:[]}));
        observe(state, "TeamMarkers", ready({Markers:[{displayName:"Other"}]}), "Self", 11);
        observe(state, "TeamMarkers", ready({Markers:[{displayName:"DifferentNearbyPeer"}]}), "Self", 11);
        state.settle(11);
        check(state.session.requestId == "nonce-1", "nearby list changes cannot reset a stable primary roster");
        menu(state, ready({menuStackA:[{menuName:"MainMenu"}]}));
        check(!state.fresh(11), "main menu invalidates room immediately");
        menu(state, ready({menuStackA:[]}));
        observe(state, "PlayerListData", ready(data), "Self", 12);
        check(!state.fresh(12), "cached old-world provider cannot re-seed a new world");
        observe(state, "PlayerListData", ready(data), "Self", 13, true);
        state.settle(13);
        check(state.fresh(13), "fresh provider push can confirm an unchanged roster");
        var previous = state.session.requestId;
        observe(state, "TeamMarkers", ready({Markers:[{displayName:"StalePeer"}]}), "Self", 14);
        observe(state, "PlayerListData", ready([{displayName:"NewPeer"}]), "Self", 15);
        state.settle(15);
        check(state.session.requestId != previous && state.names(15).join("|") == "NewPeer", "disjoint roster resets other providers");
        check(!state.fresh(30015), "observations expire at 30 seconds");
        menu(state, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
        state.settle(17);
        check(state.holding(17), "loading pauses controls without retiring a fresh world");
        observe(state, "PlayerListData", ready([{displayName:"DuringLoading"}]), "Self", 30014, true);
        check(state.names(30014).join("|") == "NewPeer", "loading callbacks cannot refresh stale world evidence");
        state.settle(30015);
        check(!state.holding(30015) && !state.fresh(30015), "long loading expires instead of renewing old world");

        var travel = new TextChatBridgeState(function() return "travel-" + ++nonce);
        menu(travel, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
        observe(travel, "PlayerListData", ready(data), "Self", 0);
        check(!travel.inWorld && !travel.fresh(0), "initial loading cannot invent an in-world session");
        menu(travel, ready({menuStackA:[]}));
        var map = {MarkerData:[{markerType:"PlayerRemote", text:"PeerA"}, {markerType:"PlayerRemote", text:"PeerB"}]};
        observe(travel, "MapMenuData", ready(map), "Self", 100);
        observe(travel, "PlayerListData", ready(data), "Self", 100);
        travel.settle(100);
        var travelNonce = travel.session.requestId;
        check(travel.names(100).join("|") == "PeerA|PeerB", "map takes precedence over other lists");
        observe(travel, "MapMenuData", ready({MarkerData:[]}), "Self", 200);
        travel.settle(200);
        check(travel.holding(200) && travel.session.requestId == travelNonce, "empty primary holds nonce even with stale auxiliary names");
        observe(travel, "MapMenuData", ready(map), "Self", 500);
        travel.settle(500);
        check(!travel.holding(500) && travel.session.requestId == travelNonce, "same roster after empty preserves confirmation");
        observe(travel, "MapMenuData", ready({MarkerData:[{markerType:"PlayerRemote", text:"PeerB"}, {markerType:"PlayerRemote", text:"PeerC"}]}), "Self", 600);
        travel.settle(600);
        check(travel.session.requestId == travelNonce, "overlapping roster churn is not a world hop");
        observe(travel, "MapMenuData", ready({MarkerData:[]}), "Self", 700);
        travel.settle(700);
        observe(travel, "MapMenuData", ready({MarkerData:[]}), "Self", 30699);
        travel.settle(30699);
        check(travel.holding(30699), "repeated empty remains bounded to original grace");
        observe(travel, "MapMenuData", ready({MarkerData:[]}), "Self", 30700);
        travel.settle(30700);
        check(!travel.holding(30700) && travel.session.requestId != travelNonce, "empty grace expires at exactly 30 seconds and retires old nonce");
        check(!travel.fresh(30700), "unchanged empty getter wrappers cannot establish a fresh solo world after expiry");
        observe(travel, "MapMenuData", ready({MarkerData:[]}), "Self", 30701, true);
        travel.settle(30701);
        check(travel.fresh(30701) && travel.names(30701).length == 0,
            "fresh solo push does not revive old player-list names");
        var publicTravel = new TextChatBridgeState(function() return "public-" + ++nonce);
        menu(publicTravel, ready({menuStackA:[]}));
        observe(publicTravel, "MapMenuData", ready(map), "Self", 100);
        observe(publicTravel, "PublicTeamsData", ready({publicTeams:[{members:[
            {playerName:"PeerA"}, {playerName:"PeerB"}]}]}), "Self", 100);
        publicTravel.settle(100);
        var publicNonce = publicTravel.session.requestId;
        observe(publicTravel, "MapMenuData", ready({MarkerData:[]}), "Self", 200);
        publicTravel.settle(200);
        check(!publicTravel.holding(200) && publicTravel.names(200).join("|") == "PeerA|PeerB"
            && publicTravel.session.requestId == publicNonce, "empty map must not hold or reset populated public-team membership");
        var collector = new TextChatHudRosterReader();
        var isolated = new TextChatBridgeState(function() return "copied-session");
        menu(isolated, ready({menuStackA:[]}));
        var nativeRows = [{displayName:"CopiedPeer"}];
        var copied = collector.provider("PlayerListData", ready(nativeRows), "Self", 100);
        isolated.observe(copied);
        copied.names[0] = "MutatedObservation";
        nativeRows[0].displayName = "MutatedNative";
        check(isolated.names(100).join("|") == "CopiedPeer", "policy retains neither native data nor caller-owned arrays");
        isolated.observe(collector.provider("PartyMenuList", side("PartyMenuList", []), "Self", 0));
        check(isolated.observedAt == 100, "an older auxiliary cache cannot age a newer observation backwards");
        var stableRows = [{displayName:"StablePeer"}];
        isolated.observe(collector.provider("PlayerListData", ready(stableRows), "Self", 200));
        isolated.observe(collector.provider("PlayerListData", ready(stableRows), "Self", 30200));
        check(!isolated.fresh(30200), "polling unchanged native cache cannot keep world fresh forever");
        isolated.observe(collector.provider("PlayerListData", ready(stableRows), "Self", 30201, true));
        check(isolated.fresh(30201), "fresh validated push can renew unchanged membership");
        continuation();
        independentLists();
        sideListsAcrossWorlds();
        Sys.println("PASS TextChatBridgeState: " + checks + " checks");
    }

    static function sample(state:TextChatBridgeState, provider:Dynamic, from:Float, until:Float):Void {
        var at = from;
        while (at <= until) {
            menu(state, ready({menuStackA:[]}));
            observe(state, "MapMenuData", provider, "Self", at); state.settle(at); at += 2000;
        }
    }
    static function continuation():Void {
        var worlds = 0;
        var map = ready({MarkerData:[{markerType:"PlayerRemote", text:"QuietPeer"}]});
        var none = ready({MarkerData:[]});
        var quiet = new TextChatBridgeState(function() return "quiet-" + ++worlds);
        menu(quiet, ready({menuStackA:[]}));
        sample(quiet, map, 0, 30000);
        check(!quiet.fresh(30000), "a list only ever read from the cache still expires at 30 seconds");
        sample(quiet, map, 32000, 34000);
        check(!quiet.fresh(34000), "an unchanged cache still cannot re-seed a world after expiry");
        observe(quiet, "MapMenuData", map, "Self", 36000, true);
        quiet.settle(36000);
        var world = quiet.session.requestId;
        sample(quiet, map, 38000, 158000);
        check(quiet.fresh(158000) && !quiet.holding(158000) && quiet.names(158000).join("|") == "QuietPeer"
            && quiet.session.requestId == world, "a published list continues through two quiet minutes in one world");
        var held = evidenceAt(quiet, 158000);
        check(158000 - held < 14000 && quiet.rosterSource(158000) == "MapMenuData",
            "continued evidence stays close to the latest settled sample");
        menu(quiet, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
        quiet.settle(160000);
        check(quiet.holding(160000) && quiet.session.requestId == world, "a short load still holds the pre-load roster");
        menu(quiet, ready({menuStackA:[]}));
        sample(quiet, map, 162000, held + 28000);
        check(quiet.fresh(held + 28000) && evidenceAt(quiet, held + 28000) == held,
            "a loading screen stops continuation and leaves only the remaining window");
        sample(quiet, map, held + 30000, held + 34000);
        check(!quiet.fresh(held + 34000) && quiet.session.requestId != world,
            "an unchanged cache is not continued after a loading screen");
        observe(quiet, "MapMenuData", map, "Self", held + 36000, true);
        quiet.settle(held + 36000);
        sample(quiet, map, held + 38000, held + 98000);
        var beforeGap = evidenceAt(quiet, held + 98000);
        check(quiet.fresh(held + 98000) && held + 98000 - beforeGap < 14000, "a publication after the load continues again");
        sample(quiet, map, held + 110000, beforeGap + 28000);
        check(quiet.fresh(beforeGap + 28000) && evidenceAt(quiet, beforeGap + 28000) == beforeGap,
            "a gap in settled samples stops continuation because it may hide a loading screen");
        sample(quiet, map, beforeGap + 30000, beforeGap + 32000);
        check(!quiet.fresh(beforeGap + 32000), "evidence left by a sample gap expires at its original deadline");

        var emptied = new TextChatBridgeState(function() return "emptied-" + ++worlds);
        menu(emptied, ready({menuStackA:[]}));
        observe(emptied, "MapMenuData", map, "Self", 0);
        observe(emptied, "MapMenuData", map, "Self", 1000, true);
        sample(emptied, map, 2000, 20000);
        var populated = emptied.session.requestId;
        observe(emptied, "MapMenuData", none, "Self", 21000, true);
        sample(emptied, none, 22000, 50000);
        check(emptied.holding(50000) && emptied.session.requestId == populated && evidenceAt(emptied, 50000) == 21000,
            "an emptied roster is held for its grace period, not continued");
        sample(emptied, none, 52000, 56000);
        check(!emptied.fresh(56000) && emptied.session.requestId != populated,
            "an emptied roster cannot become a solo world without a new publication");
        observe(emptied, "MapMenuData", none, "Self", 58000, true);
        emptied.settle(58000);
        var solo = emptied.session.requestId;
        sample(emptied, none, 60000, 180000);
        check(emptied.fresh(180000) && !emptied.holding(180000) && emptied.names(180000).length == 0
            && emptied.session.requestId == solo, "a published solo world stays fresh while the player remains in it");
        emptied.restart();
        for (entry in readers) if (entry.state == emptied) entry.reader.clear();
        sample(emptied, none, 182000, 210000);
        check(emptied.fresh(210000) && evidenceAt(emptied, 210000) == 182000,
            "after the reader restarts a cached list is a first sighting again and is not continued");

        var inWorldMenu = ready({menuStackA:[]});
        var notReady:Dynamic = {isTest:false, dataReady:false, data:null};
        var unread = new TextChatBridgeState(function() return "unread-" + ++worlds);
        menu(unread, inWorldMenu);
        observe(unread, "MapMenuData", map, "Self", 0); unread.settle(0);
        observe(unread, "MapMenuData", map, "Self", 2000, true);
        sample(unread, map, 2000, 40000);
        var confirmed = evidenceAt(unread, 40000);
        check(unread.fresh(40000) && 40000 - confirmed < 14000, "clean samples continue a published list");
        var at = 42000.0;
        while (at <= confirmed + 28000) {
            menu(unread, inWorldMenu); observe(unread, "MapMenuData", notReady, "Self", at); unread.settle(at); at += 2000;
        }
        check(unread.fresh(confirmed + 28000) && evidenceAt(unread, confirmed + 28000) == confirmed,
            "a list whose provider is not ready is not continued");
        while (at <= confirmed + 34000) {
            menu(unread, inWorldMenu); observe(unread, "MapMenuData", notReady, "Self", at); unread.settle(at); at += 2000;
        }
        check(!unread.fresh(confirmed + 34000), "an unreadable list expires at the deadline of its last clean sample");

        var menuless = new TextChatBridgeState(function() return "menuless-" + ++worlds);
        menu(menuless, inWorldMenu);
        observe(menuless, "MapMenuData", map, "Self", 0); menuless.settle(0);
        observe(menuless, "MapMenuData", map, "Self", 2000, true);
        menuless.settle(2000);
        at = 4000.0;
        while (at <= 30000) {
            menuless.readProblem("MenuStackData");
            observe(menuless, "MapMenuData", map, "Self", at); menuless.settle(at); at += 2000;
        }
        check(menuless.fresh(30000) && evidenceAt(menuless, 30000) == 2000,
            "a list is not continued while the menu cannot be read, even if the list still reads cleanly");
        menuless.readProblem("MenuStackData");
        observe(menuless, "MapMenuData", map, "Self", 34000); menuless.settle(34000);
        check(!menuless.fresh(34000), "an unread menu lets the evidence expire instead of holding the old world");

        var skipped = new TextChatBridgeState(function() return "skipped-" + ++worlds);
        menu(skipped, inWorldMenu);
        observe(skipped, "MapMenuData", map, "Self", 0); skipped.settle(0);
        observe(skipped, "MapMenuData", map, "Self", 2000, true);
        sample(skipped, map, 2000, 12000);
        menu(skipped, inWorldMenu); skipped.settle(14000);
        check(evidenceAt(skipped, 14000) == 2000, "a sample that did not read the list does not continue it");
        observe(skipped, "MapMenuData", map, "Self", 16000); skipped.settle(16000);
        check(evidenceAt(skipped, 16000) == 2000, "a sample that did not read the menu does not continue the list");
        menu(skipped, inWorldMenu); observe(skipped, "MapMenuData", map, "Self", 18000);
        skipped.readProblem("MapMenuData"); skipped.settle(18000);
        check(evidenceAt(skipped, 18000) == 2000, "a failed read after a clean one is not a sample");
        menu(skipped, inWorldMenu); observe(skipped, "MapMenuData", map, "Self", 20000);
        observe(skipped, "MapMenuData", notReady, "Self", 20000); skipped.settle(20000);
        check(evidenceAt(skipped, 20000) == 2000, "a provider that stops being ready after a clean read is not a sample");
        menu(skipped, inWorldMenu); observe(skipped, "MapMenuData", map, "Self", 22000);
        skipped.readProblem("MenuStackData"); skipped.settle(22000);
        check(evidenceAt(skipped, 22000) == 2000, "a failed menu read after a clean one is not a sample");
        sample(skipped, map, 24000, 60000);
        check(skipped.fresh(60000) && 60000 - evidenceAt(skipped, 60000) < 14000,
            "failed reads skip those samples and continuation resumes with the next clean one");

        var near = ready({Markers:[{name:"NearbyPeer"}]});
        var nearby = new TextChatBridgeState(function() return "nearby-" + ++worlds);
        menu(nearby, inWorldMenu);
        observe(nearby, "MapMenuData", map, "Self", 0);
        observe(nearby, "TeamMarkers", near, "Self", 0); nearby.settle(0);
        observe(nearby, "TeamMarkers", near, "Self", 2000, true);
        at = 2000.0;
        while (at <= 28000) {
            menu(nearby, inWorldMenu); observe(nearby, "MapMenuData", map, "Self", at);
            observe(nearby, "TeamMarkers", near, "Self", at); nearby.settle(at); at += 2000;
        }
        check(nearby.fresh(28000) && nearby.rosterSource(28000) == "MapMenuData", "the cached map roster is selected");
        while (at <= 34000) {
            menu(nearby, inWorldMenu); observe(nearby, "MapMenuData", map, "Self", at);
            observe(nearby, "TeamMarkers", near, "Self", at); nearby.settle(at); at += 2000;
        }
        check(!nearby.fresh(34000), "a published nearby list cannot keep a world alive after its unpublished roster expires");

        var teams = ready({publicTeams:[{members:[{playerName:"QuietPeer"}, {playerName:"TeamPeer"}]}]});
        var unselected = new TextChatBridgeState(function() return "unselected-" + ++worlds);
        menu(unselected, inWorldMenu);
        observe(unselected, "MapMenuData", map, "Self", 0);
        observe(unselected, "PublicTeamsData", teams, "Self", 0); unselected.settle(0);
        observe(unselected, "MapMenuData", map, "Self", 2000, true);
        observe(unselected, "PublicTeamsData", teams, "Self", 2000, true);
        at = 2000.0;
        while (at <= 60000) {
            menu(unselected, inWorldMenu); observe(unselected, "MapMenuData", map, "Self", at);
            observe(unselected, "PublicTeamsData", teams, "Self", at); unselected.settle(at); at += 2000;
        }
        check(unselected.fresh(60000) && unselected.rosterSource(60000) == "MapMenuData"
            && unselected.names(60000).join("|") == "QuietPeer", "the selected map roster is continued");
        observe(unselected, "MapMenuData", none, "Self", 61000, true);
        menu(unselected, inWorldMenu); observe(unselected, "PublicTeamsData", teams, "Self", 62000); unselected.settle(62000);
        check(unselected.holding(62000) && unselected.names(62000).length == 0,
            "an unselected list keeps its own age and cannot stand in for an emptied roster a minute later");
    }

    static function independentLists():Void {
        var keys = ["PlayerListData", "PartyMenuList", "TeamMarkers"];
        var rows = [{name:"Player_B"}];
        var world = ready({menuStackA:[]});
        for (unconfirmed in ["", "PlayerListData", "PartyMenuList", "TeamMarkers"]) {
            var state = new TextChatBridgeState(function() return "quiet");
            for (step in 0...22) {
                menu(state, world);
                for (key in keys) {
                    var data:Dynamic = key == "PlayerListData" ? ready(rows) : side(key, rows);
                    observe(state, key, data, "Player_A", step * 2000, step == 1 && key != unconfirmed);
                }
                state.settle(step * 2000);
            }
            if (unconfirmed == "PlayerListData") {
                check(!state.fresh(42000), "auxiliary pushes cannot renew server");
                continue;
            }
            for (key in keys) {
                var list = state.list(key, 42000, "Player_A");
                check(key == unconfirmed && key != "PartyMenuList" ? list == null : list != null && list.at >= 36000,
                    "independent quiet list " + key);
            }
            menu(state, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
            for (step in 22...36) {
                menu(state, world);
                for (key in keys) {
                    var data:Dynamic = key == "PlayerListData" ? ready(rows) : side(key, rows);
                    observe(state, key, data, "Player_A", step * 2000);
                }
                state.settle(step * 2000);
            }
            for (key in keys) check((state.list(key, 70000, "Player_A") == null) == (key != "PartyMenuList"),
                "loading ends continuation of every list but the party");
        }
    }

    static function sideListsAcrossWorlds():Void {
        var party = side("PartyMenuList", [{name:"Player_A"}, {name:"Player_B"}]);
        var near = side("TeamMarkers", [{displayName:"Player_A", isLocalPlayer:true}, {displayName:"Player_C<Title>"}]);
        var map = function(name:String) return ready({MarkerData:[{markerType:"PlayerRemote", text:name}]});
        var worlds = 0;
        var state = new TextChatBridgeState(function() return "side-" + ++worlds);
        var names = function(key:String, now:Float):String {
            var list = state.list(key, now, "Player_A");
            return list == null ? "none" : list.names.join("|");
        };
        var step = function(at:Float, player:String, nearPushed:Bool = false) {
            menu(state, ready({menuStackA:[]}));
            observe(state, "MapMenuData", map(player), "Player_A", at);
            observe(state, "PartyMenuList", party, "Player_A", at);
            observe(state, "TeamMarkers", near, "Player_A", at, nearPushed);
            state.settle(at);
        };
        step(0, "Player_D");
        step(2000, "Player_E", true);
        check(worlds == 2 && names("PartyMenuList", 2000) == "Player_B" && names("TeamMarkers", 2000) == "Player_C",
            "a replaced roster without a loading screen keeps both side lists");
        menu(state, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
        state.settle(4000);
        step(6000, "Player_F");
        check(worlds == 3 && names("PartyMenuList", 6000) == "Player_B" && names("TeamMarkers", 6000) == "none",
            "a world hop keeps the party and drops the old nearby list");
        step(8000, "Player_F", true);
        check(names("TeamMarkers", 8000) == "Player_C", "a new publication restores the nearby list");
        for (key in ["PartyMenuList", "TeamMarkers"]) for (placeholder in [null, {isTest:true, dataReady:false, data:{}}])
            check(new TextChatHudRosterReader().provider(key, placeholder, "Player_A", 0).reason != "", "a placeholder is no empty " + key);
        menu(state, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
        for (tick in 5...25) state.settle(tick * 2000);
        step(50000, "Player_F");
        step(52000, "Player_F");
        check(names("PartyMenuList", 52000) == "Player_B", "an unchanged party returns after a long loading screen");
        menu(state, {isTest:false, dataReady:false, data:null});
        check(state.inWorld && names("PartyMenuList", 52000) == "Player_B", "an unreadable menu is not the main menu");
        menu(state, ready({menuStackA:[{menuName:"MainMenu"}]}));
        step(54000, "Player_G");
        check(names("PartyMenuList", 54000) == "none", "the main menu blocks the cached party");
        menu(state, ready({menuStackA:[{menuName:"MainMenu"}]}));
        observe(state, "PartyMenuList", party, "Player_A", 55000, true);
        menu(state, ready({menuStackA:[{menuName:"LoadingMenu"}]}));
        observe(state, "TeamMarkers", near, "Player_A", 56000, true);
        step(58000, "Player_G");
        check(names("PartyMenuList", 58000) == "Player_B" && names("TeamMarkers", 58000) == "Player_C",
            "lists published behind the menu and the loading screen count once the world is back");

        var replaced = new TextChatBridgeState(function() return "replaced-" + ++worlds);
        menu(replaced, ready({menuStackA:[]}));
        observe(replaced, "MapMenuData", map("Player_D"), "Player_A", 0); replaced.settle(0);
        observe(replaced, "MapMenuData", map("Player_E"), "Player_A", 2000);
        observe(replaced, "TeamMarkers", near, "Player_A", 2000); replaced.settle(2000);
        check(replaced.list("TeamMarkers", 2000, "Player_A") != null, "a replaced roster keeps a first nearby list");
        observe(replaced, "TeamMarkers", near, "Player_A", 4000, true);
        for (tick in 2...15) {
            var at = tick * 2000;
            menu(replaced, ready({menuStackA:[]}));
            observe(replaced, "MapMenuData", map("Player_E"), "Player_A", at, true);
            if (tick < 14) replaced.readProblem("TeamMarkers");
            else observe(replaced, "TeamMarkers", near, "Player_A", at);
            replaced.settle(at);
        }
        check(replaced.fresh(28000) && replaced.list("TeamMarkers", 28000, "Player_A") == null,
            "an expired nearby list does not return from the cache");
    }
}
