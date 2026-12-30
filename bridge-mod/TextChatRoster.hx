class TextChatRoster {
    public static var lastSelfName:String = "";

    public static function field(value:Dynamic, key:String):Dynamic {
        if (value == null) return null;
        try { var result = Reflect.field(value, key); if (result != null) return result; } catch (e:Dynamic) {}
        try { return untyped value[key]; } catch (e:Dynamic) { return null; }
    }

    public static function readNames(key:String, data:Dynamic, localName:String):Array<String> {
        if (key != "MapMenuData" && key != "PublicTeamsData") return null;
        lastSelfName = "";
        var result:Array<String> = [];
        var add = function(value:Dynamic):Void {
            if (value == null) return;
            var name = Std.string(value);
            var title = name.indexOf("<");
            if (title >= 0) name = name.substr(0, title);
            name = StringTools.trim(StringTools.replace(name, "|", ""));
            if (name.length > 0 && name.toLowerCase() != localName.toLowerCase()
                    && result.indexOf(name) < 0 && result.length < 48) result.push(name);
        };
        var rows:Dynamic = key == "MapMenuData" ? field(data, "MarkerData") : field(data, "publicTeams");
        var length:Dynamic = field(rows, "length");
        if (!Std.isOfType(length, Int) && !Std.isOfType(length, Float)) return null;
        var n:Int = Std.int(length);
        if (n != length || n < 0 || n > 2048) return null;
        for (i in 0...n) try {
            var row:Dynamic = rows[i];
            if (key == "MapMenuData") {
                var marker = field(row, "markerType");
                if (marker == "PlayerRemote") add(field(row, "text"));
                else if (marker == "PlayerLocal") lastSelfName = cleanName(field(row, "text"));
            } else {
                var members:Dynamic = field(row, "members");
                var count:Dynamic = field(members, "length");
                if (!Std.isOfType(count, Int) && !Std.isOfType(count, Float)) return null;
                var memberCount:Int = Std.int(count);
                if (memberCount != count || memberCount < 0 || memberCount > 24) return null;
                for (j in 0...memberCount) {
                    var member = members[j];
                    var memberName = cleanName(field(member, "playerName"));
                    if (field(member, "isLocalPlayer") == true || field(member, "isLocal") == true
                            || field(member, "isSelf") == true || memberName.toLowerCase() == localName.toLowerCase())
                        lastSelfName = memberName;
                    else add(memberName);
                }
            }
        } catch (e:Dynamic) { return null; }
        result.sort(function(a,b) return a < b ? -1 : a > b ? 1 : 0);
        return result;
    }

    public static function cleanName(value:Dynamic):String {
        if (value == null) return "";
        var name:String = "";
        try { name = Std.string(value); } catch (_:Dynamic) { return ""; }
        name = name.split("~").join(" ").split("\r").join(" ").split("\n").join(" ");
        name = name.split("\\u0000").join("").split("u0000").join("");
        var clean = "";
        for (i in 0...name.length) if (name.charCodeAt(i) >= 32 && name.charCodeAt(i) != 127) clean += name.charAt(i);
        var title = clean.indexOf("<");
        if (title >= 0) clean = clean.substr(0, title);
        clean = StringTools.trim(StringTools.replace(clean, "|", ""));
        return clean.length > 64 ? clean.substr(0, 64) : clean;
    }
}
