class TextChatIdentity {
    public static inline var PLACEHOLDER:String = "Wanderer";
    public static inline var MAX_NAME_LENGTH:Int = 64;

    public static function normalizeDisplayName(value:String):String {
        if (value == null) return "";
        var name:String = StringTools.trim(value);
        if (name.length == 0 || name == PLACEHOLDER) return "";
        return name.length > MAX_NAME_LENGTH ? name.substr(0, MAX_NAME_LENGTH) : name;
    }

    /** The key of the account in the token file. The Text Chat mod joins the two halves as decimal text. */
    public static function accountId(value:Dynamic):String {
        var hi = unsigned(TextChatRoster.field(value, "hi"));
        var lo = unsigned(TextChatRoster.field(value, "lo"));
        return hi == "" || hi == "0" || lo == "" ? "" : hi + lo;
    }

    static function unsigned(value:Dynamic):String {
        if (!Std.isOfType(value, Float)) return "";
        var number:Float = value;
        if (number != Math.ffloor(number) || Math.abs(number) >= 4294967296.0) return "";
        return Std.string(number < 0 ? number + 4294967296.0 : number);
    }
}
