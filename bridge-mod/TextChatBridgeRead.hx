class TextChatBridgeRead {
    public static function retryDelay(failures:Int):Int {
        return failures <= 1 ? 2000 : failures == 2 ? 4000 : failures == 3 ? 8000 : failures == 4 ? 16000 : 30000;
    }
}
