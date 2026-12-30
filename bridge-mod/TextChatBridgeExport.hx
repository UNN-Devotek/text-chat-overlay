class TextChatBridgeExport {
    // The mod takes a sample every 2 seconds, so this gives a write every 10 seconds.
    static inline var REPEAT:Float = 9000;
    // A synchronous extender write can stall the HUD.
    static inline var PAUSE:Float = 5000;
    var clock:Void->Float;
    var saved:String = "";
    var explained:String = "";
    var endedAt:Float = -REPEAT;
    public function new(clock:Void->Float) { this.clock = clock; }

    public function write(document:Dynamic, save:String->Bool):Void {
        var content = haxe.Json.stringify(document);
        var pause = clock() - endedAt;
        if (pause < PAUSE || content == saved && pause < REPEAT) return;
        saved = save('{"time":' + Date.now().getTime() + "," + content.substr(1)) ? content : "";
        endedAt = clock();
    }

    /** Until the first document. The overlay ignores a file without a name. */
    public function explain(reason:String, save:String->Bool):Void {
        if (saved != "" || reason == explained || clock() - endedAt < PAUSE) return;
        if (save('{"error":' + haxe.Json.stringify(reason) + "}")) explained = reason;
        endedAt = clock();
    }
}
