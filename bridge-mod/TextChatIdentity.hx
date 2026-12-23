class TextChatIdentity {
    public static inline var PLACEHOLDER:String = "Wanderer";
    public static inline var MAX_NAME_LENGTH:Int = 64;

    public static function normalizeDisplayName(value:String):String {
        if (value == null) return "";
        var name:String = StringTools.trim(value);
        if (name.length == 0 || name == PLACEHOLDER) return "";
        return name.length > MAX_NAME_LENGTH ? name.substr(0, MAX_NAME_LENGTH) : name;
    }
}
