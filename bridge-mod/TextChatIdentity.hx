class TextChatIdentity {
    public static inline var PLACEHOLDER:String = "Wanderer";
    public static inline var MAX_NAME_LENGTH:Int = 64;

    public static function normalizeDisplayName(value:String):String {
        if (value == null) return "";
        var name:String = StringTools.trim(value);
        if (name.length == 0 || name == PLACEHOLDER) return "";
        return name.length > MAX_NAME_LENGTH ? name.substr(0, MAX_NAME_LENGTH) : name;
    }

    /** The decimal key of the account in the token file. The HUD has only the two 32-bit halves. */
    public static function accountId(value:Dynamic):String {
        var hi = TextChatRoster.field(value, "hi");
        var lo = TextChatRoster.field(value, "lo");
        if (!Std.isOfType(hi, Float) || !Std.isOfType(lo, Float)) return "";
        var id = haxe.Int64.make(Std.int(hi), Std.int(lo));
        return haxe.Int64.isZero(id) ? "" : haxe.Int64.toStr(id);
    }
}
