class TextChatHudRosterReader {
    public function new() {}
    static function sideList(key:String):Bool return key == "PartyMenuList" || key == "TeamMarkers";
    public static function field(value:Dynamic, key:String):Dynamic return TextChatRoster.field(value, key);
    public static function providerReason(provider:Dynamic):String {
        if (provider == null) return "missing provider";
        if (field(provider, "isTest") == true) return "test provider";
        return field(provider, "dataReady") == true ? "" : "not ready";
    }
    static function count(rows:Dynamic, limit:Int):Int {
        var length:Dynamic = field(rows, "length");
        if (!Std.isOfType(length, Int) && !Std.isOfType(length, Float)) return -1;
        var n:Float = length;
        return Math.isFinite(n) && n >= 0 && n <= limit && n == Math.floor(n) ? Std.int(n) : -1;
    }
    public static function menu(provider:Dynamic):TextChatMenuObservation {
        var result = new TextChatMenuObservation();
        if (providerReason(provider) != "") return result;
        var rows = field(field(provider, "data"), "menuStackA");
        var n = count(rows, 128);
        if (n < 0) return result;
        result.allowed = true;
        for (i in 0...n) try {
            var name = field(rows[i], "menuName");
            if (name == "MainMenu") result.allowed = false;
            if (name == "LoadingMenu") result.loading = true;
        } catch (_:Dynamic) { return result; }
        result.valid = true;
        return result;
    }
    public function provider(key:String, value:Dynamic, localName:String):TextChatRosterObservation {
        // The game fills side lists that it still flags as test data. Its placeholder has no list.
        var reason = sideList(key) ? "" : providerReason(value);
        if (reason != "") return new TextChatRosterObservation(key, reason);
        return payload(key, field(value, "data"), localName);
    }

    // GFx rejects a unified map, team and auxiliary decoder at method entry.
    function payload(key:String, data:Dynamic, localName:String):TextChatRosterObservation {
        var result = new TextChatRosterObservation(key);
        var rows:Dynamic = null;
        var names:Array<String> = null;
        var selfName:String = "";
        if (key == "MapMenuData" || key == "PublicTeamsData") {
            rows = field(data, key == "MapMenuData" ? "MarkerData" : "publicTeams");
            if (count(rows, 2048) < 0) { result.reason = "invalid list"; return result; }
            names = TextChatRoster.readNames(key, data, localName);
            if (names != null) selfName = TextChatRoster.lastSelfName;
        } else {
            if (key == "TeamMarkers") rows = field(data, "Markers");
            else if (key == "PartyMenuList") rows = field(data, "members");
            else if (key == "PlayerListData") rows = data;
            else { result.reason = "unknown source"; return result; }
            var n = count(rows, 2048);
            if (n < 0) { result.reason = "invalid list"; return result; }
            var labels = key == "PartyMenuList" ? ["name"] : ["displayName", "characterName", "name", "playerName"];
            var auxiliary = readAuxiliary(rows, n, localName, labels);
            if (auxiliary != null) { names = auxiliary.names; selfName = auxiliary.selfName; }
        }
        if (names == null) { result.reason = "unreadable entries"; return result; }
        var local = TextChatRoster.cleanName(localName).toLowerCase();
        for (name in names) {
            var clean = TextChatRoster.cleanName(name);
            if (clean.length > 0 && clean.toLowerCase() != local && result.names.indexOf(clean) < 0
                    && result.names.length < 48) result.names.push(clean);
        }
        result.names.sort(compare);
        result.selfName = TextChatRoster.cleanName(selfName);
        return result;
    }

    function readAuxiliary(rows:Dynamic, n:Int, localName:String, labels:Array<String>):{names:Array<String>, selfName:String} {
        var names:Array<String> = [];
        var local = TextChatRoster.cleanName(localName).toLowerCase();
        var damaged = false;
        var selfName = "";
        for (i in 0...n) {
            try {
                var row:Dynamic = rows[i];
                if (row == null) continue;
                if (field(row, "isLocalPlayer") == true || field(row, "isLocal") == true || field(row, "isSelf") == true) {
                    for (candidate in labels) {
                        var ownValue:Dynamic = field(row, candidate);
                        if (ownValue != null && Std.string(ownValue).length > 0) { selfName = TextChatRoster.cleanName(Std.string(ownValue)); break; }
                    }
                    continue;
                }
                var name:String = "";
                for (candidate in labels) {
                    var value:Dynamic = field(row, candidate);
                    if (value != null && Std.string(value).length > 0) { name = Std.string(value); break; }
                }
                name = TextChatRoster.cleanName(name);
                if (name.length > 0 && name.toLowerCase() != local && names.indexOf(name) < 0
                        && names.length < 48) names.push(name);
            } catch (_:Dynamic) {
                damaged = true;
            }
        }
        return damaged ? null : {names:names, selfName:selfName};
    }

    static function compare(a:String, b:String):Int return a < b ? -1 : a > b ? 1 : 0;
}

class TextChatRosterObservation {
    public var key:String;
    public var reason:String;
    public var names:Array<String> = [];
    public var selfName:String = "";
    public function new(key:String, reason:String = "") { this.key = key; this.reason = reason; }
}

class TextChatMenuObservation {
    public var valid:Bool = false;
    public var allowed:Bool = false;
    public var loading:Bool = false;
    public function new() {}
}
