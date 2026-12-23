class TextChatServerSession {
    public var requestId(default, null):String = "";
    public function new() {}
    public function begin(id:String):Void { requestId = id; }
}
