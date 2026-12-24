import TextChatHudRosterReader.TextChatRosterObservation;
import TextChatHudRosterReader.TextChatMenuObservation;

/** What the HUD shows in one sample. */
class TextChatBridgeState {
    static inline var NEARBY:String = "TeamMarkers";

    public var worldId:String = "";
    /** Null if the HUD does not tell. */
    public var wanted:Null<Bool> = null;
    var lists:Array<TextChatRosterObservation> = [];
    var menuRead:Bool = false;
    var playing:Bool = false;
    var nearbyBlocked:Bool = false;
    public function new() {}

    public function beginSample():Void {
        worldId = ""; wanted = null; lists = []; menuRead = false;
    }
    public function menu(observation:TextChatMenuObservation):Void {
        if (!observation.valid) return;
        menuRead = true;
        var wasPlaying = playing;
        playing = observation.allowed && !observation.loading;
        // The game keeps the nearby players of the place before a loading screen.
        if (wasPlaying && !playing) nearbyBlocked = true;
    }
    public function published(key:String):Void {
        if (key == NEARBY) nearbyBlocked = false;
    }
    public function inWorld():Bool return menuRead && playing;

    public function observe(observation:TextChatRosterObservation):Void {
        if (observation.reason != "" || observation.key == NEARBY && nearbyBlocked) return;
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
            if (empty == null) empty = list;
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
