import TextChatHudRosterReader.TextChatRosterObservation;
import TextChatHudRosterReader.TextChatMenuObservation;

/** What the HUD shows in one sample. */
class TextChatBridgeState {
    static inline var NEARBY:String = "TeamMarkers";
    public static var LISTS:Array<String> = ["PlayerListData", "PartyMenuList", "TeamMarkers", "MapMenuData", "PublicTeamsData"];

    public var worldId:String = "";
    /** Null if the HUD does not tell. */
    public var wanted:Null<Bool> = null;
    var lists:Array<TextChatRosterObservation> = [];
    var menuRead:Bool = false;
    var allowed:Bool = false;
    var playing:Bool = false;
    /** Lists of the earlier place, which the game has not published since. */
    var stale:Array<String> = [];
    public function new() {}

    public function beginSample():Void {
        worldId = ""; wanted = null; lists = []; menuRead = false;
    }
    public function menu(observation:TextChatMenuObservation):Void {
        if (!observation.valid) return;
        menuRead = true;
        var wasAllowed = allowed;
        var wasPlaying = playing;
        allowed = observation.allowed;
        playing = allowed && !observation.loading;
        // The game keeps the lists of the world before the main menu, and the nearby players of the place before a loading screen.
        if (wasAllowed && !allowed) stale = LISTS.copy();
        else if (wasPlaying && !playing && stale.indexOf(NEARBY) < 0) stale.push(NEARBY);
    }
    public function published(key:String):Void {
        stale.remove(key);
    }
    public function inWorld():Bool return menuRead && playing;

    public function observe(observation:TextChatRosterObservation):Void {
        if (observation.reason != "" || stale.indexOf(observation.key) >= 0) return;
        lists.push(observation);
    }
    function find(key:String):TextChatRosterObservation {
        for (list in lists) if (list.key == key) return list;
        return null;
    }
    function server():TextChatRosterObservation {
        var empty = null;
        // The map can stay empty after fast travel while public teams are populated.
        for (key in ["MapMenuData", "PlayerListData", "PublicTeamsData"]) {
            var list = find(key);
            if (list != null && list.names.length > 0) return list;
            // Public teams leave out the players without one.
            if (empty == null && key != "PublicTeamsData") empty = list;
        }
        return empty;
    }
    function ownName(account:String):String {
        if (account != "") return account;
        var source = server();
        if (source != null && source.selfName != "") return source.selfName;
        for (list in lists) if (list.selfName != "") return list.selfName;
        return "";
    }

    /** Null outside a world and without an own name. */
    public function document(account:String, accountId:String):Dynamic {
        var own = ownName(account);
        if (!inWorld() || own == "") return null;
        var result:Dynamic = {name:own};
        // The JSON writer of the game writes null as {}.
        if (accountId != "") result.id = accountId;
        if (worldId != "") result.worldId = worldId;
        if (wanted != null) result.wanted = wanted;
        for (entry in [{key:"server", list:server()}, {key:"party", list:find("PartyMenuList")}, {key:"nearby", list:find(NEARBY)}])
            if (entry.list != null) Reflect.setField(result, entry.key,
                [for (name in entry.list.names) if (name.toLowerCase() != own.toLowerCase()) name]);
        return result;
    }
}
