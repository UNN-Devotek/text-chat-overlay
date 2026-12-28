import TextChatHudRosterReader.TextChatRosterObservation;
import TextChatHudRosterReader.TextChatMenuObservation;

/** What the HUD shows in one sample. */
class TextChatBridgeState {
    static inline var NEARBY:String = "TeamMarkers";
    public static var KEYS:Array<String> = ["PlayerListData", "PartyMenuList", "TeamMarkers", "MapMenuData", "PublicTeamsData", "CharacterInfoData"];

    public var world:Dynamic = null;
    /** The value of the HUD. Null if it does not tell. */
    public var wanted:Dynamic = null;
    var lists:Array<TextChatRosterObservation> = [];
    var menuRead:Bool = false;
    var allowed:Bool = false;
    var playing:Bool = false;
    /** Lists of the earlier place, which the game has not published since. */
    var stale:Array<String> = [];
    public function new() {}

    public function beginSample():Void {
        world = null; wanted = null; lists = []; menuRead = false;
    }
    public function menu(observation:TextChatMenuObservation):Void {
        if (!observation.valid) return;
        menuRead = true;
        var wasAllowed = allowed;
        var wasPlaying = playing;
        allowed = observation.allowed;
        playing = allowed && !observation.loading;
        // The game keeps the lists of the world before the main menu, and the nearby players of the place before a loading screen.
        if (wasAllowed && !allowed) stale = KEYS.copy();
        else if (wasPlaying && !playing && stale.indexOf(NEARBY) < 0) stale.push(NEARBY);
    }
    public function published(key:String):Void {
        // Array.remove calls removeAt, which the script runtime of the game lacks.
        if (stale.indexOf(key) >= 0) stale = [for (entry in stale) if (entry != key) entry];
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
        if (world != null) {
            result.worldId = world.id;
            if (world.details != null) {
                result.worldType = world.details.worldType;
                result.worldRegion = world.details.worldRegion;
                result.isOwner = world.details.isOwner;
            }
        }
        if (wanted != null) result.wanted = wanted == true;
        var players = server();
        var party = find("PartyMenuList");
        var nearby = find(NEARBY);
        if (players != null) result.server = others(players.names, own);
        if (party != null) result.party = others(party.names, own);
        if (nearby != null) result.nearby = others(nearby.names, own);
        return result;
    }
    static function others(names:Array<String>, own:String):Array<String> {
        var result:Array<String> = [];
        for (name in names) if (name.toLowerCase() != own.toLowerCase()) result.push(name);
        return result;
    }
}
