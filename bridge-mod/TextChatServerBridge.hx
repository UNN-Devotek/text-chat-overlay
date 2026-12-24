import flash.display.MovieClip;
import flash.display.DisplayObjectContainer;
import flash.events.Event;
import flash.events.TimerEvent;
import flash.utils.Timer;

class TextChatServerBridge extends MovieClip {
    public var textChatServerBridgeMarker:Bool = false;
    var api:TextChatBridgeStorage = null;
    var exporter:TextChatBridgeExport;
    var manager:Dynamic = null;
    var timer:Timer;
    var state:TextChatBridgeState = new TextChatBridgeState();
    var reader:TextChatHudRosterReader = new TextChatHudRosterReader();
    var callbacks:Array<{key:String, callback:Dynamic}> = [];
    var disposed:Bool = false;
    var displayName:String = "";
    var accountId:String = "";
    var nextDiscovery:Float = 0;
    var tickBusy:Bool = false;
    var step:String = "";
    var pushes:Array<{key:String, provider:Dynamic}> = [];
    var readRetries:Array<{key:String, failures:Int, after:Float}> = [];

    public function new() {
        super();
        mouseEnabled = false;
        mouseChildren = false;
        exporter = new TextChatBridgeExport(function() return flash.Lib.getTimer());
        addEventListener(Event.REMOVED_FROM_STAGE, removed);
        if (stage != null) start(null); else addEventListener(Event.ADDED_TO_STAGE, start);
    }
    static function main():Void { flash.Lib.current.addChild(new TextChatServerBridge()); }
    function start(_:Event):Void {
        removeEventListener(Event.ADDED_TO_STAGE, start);
        timer = new Timer(2000);
        timer.addEventListener(TimerEvent.TIMER, tick);
        timer.start();
    }
    static function field(value:Dynamic, key:String):Dynamic { return TextChatRoster.field(value, key); }

    function competingMod():Bool {
        if (stage == null) return false;
        var queue:Array<Dynamic> = [stage];
        var scanned = 0;
        while (queue.length > 0 && scanned++ < 512) {
            var node = queue.shift();
            if (node != this && field(node, "textChatServerBridgeMarker") == true) return true;
            if (Std.isOfType(node, DisplayObjectContainer)) {
                var container:DisplayObjectContainer = cast node;
                for (i in 0...Std.int(Math.min(container.numChildren, 128))) queue.push(container.getChildAt(i));
            }
        }
        return false;
    }
    function findManager():Dynamic {
        var candidates:Array<Dynamic> = [];
        try { candidates.push(untyped __global__["flash.utils.getDefinitionByName"]("Shared.AS3.Data.BSUIDataManager")); } catch (_:Dynamic) {}
        try { candidates.push(untyped __global__["BSUIDataManager"]); } catch (_:Dynamic) {}
        var scope:Dynamic = this;
        for (_ in 0...16) {
            if (scope == null) break;
            candidates.push(field(scope, "BSUIDataManager")); scope = field(scope, "parent");
        }
        if (stage != null) for (i in 0...Std.int(Math.min(stage.numChildren, 32))) candidates.push(field(stage.getChildAt(i), "BSUIDataManager"));
        for (candidate in candidates) if (candidate != null) try {
            if (disposed) return null;
            candidate.GetDataFromClient("AccountInfoData"); return disposed ? null : candidate;
        } catch (_:Dynamic) {}
        return null;
    }
    function detach():Void {
        if (manager != null) for (item in callbacks) try { manager.Unsubscribe(item.key, item.callback); } catch (_:Dynamic) {}
        callbacks = [];
        pushes = [];
        readRetries = [];
        state = new TextChatBridgeState();
    }
    function subscribe(key:String):Void {
        if (disposed || manager == null) return;
        var owner = manager;
        var callback:Dynamic = function(event:Dynamic):Void {
            if (disposed || manager != owner) return;
            // GetDataFromClient can return an older cache here and re-enter native dispatch.
            var provider = field(event, "fromClient");
            if (provider == null) provider = field(event, "target");
            if (provider == null || field(provider, "dataReady") == null) return;
            var entry = null;
            for (item in pushes) if (item.key == key) entry = item;
            if (entry == null) pushes.push({key:key, provider:provider}); else entry.provider = provider;
            state.published(key);
            // A loading screen can be shorter than the time between two samples.
            if (key == "MenuStackData") try { observe(key); } catch (_:Dynamic) {}
        };
        try {
            owner.Subscribe(key, callback);
            if (disposed || manager != owner) {
                try { owner.Unsubscribe(key, callback); } catch (_:Dynamic) {}
                return;
            }
            callbacks.push({key:key, callback:callback});
        }
        catch (_:Dynamic) {}
    }
    function observe(key:String):Void {
        var owner = manager;
        var provider:Dynamic = null;
        for (entry in pushes) if (entry.key == key) provider = entry.provider;
        if (provider == null) provider = owner.GetDataFromClient(key);
        if (disposed || manager != owner) return;
        decode(key, provider);
    }
    // Not part of observe: the game refuses the joined method with error 1014 when it is entered.
    function decode(key:String, provider:Dynamic):Void {
        if (key == "MenuStackData") state.menu(TextChatHudRosterReader.menu(provider));
        else if (key == "AccountInfoData") account(provider);
        else if (!state.inWorld()) return;
        else if (key == "CharacterInfoData") state.wanted = field(field(provider, "data"), "wanted");
        else state.observe(reader.provider(key, provider, displayName));
    }
    function account(provider:Dynamic):Void {
        if (TextChatHudRosterReader.providerReason(provider) != "") return;
        var data = field(provider, "data");
        var name = TextChatIdentity.normalizeDisplayName(TextChatRoster.cleanName(field(data, "name")));
        if (name == "") name = TextChatIdentity.normalizeDisplayName(TextChatRoster.cleanName(field(field(data, "account"), "name")));
        if (name == "") return;
        displayName = name;
        accountId = TextChatIdentity.accountId(field(data, "accountId"));
    }
    /** A source that fails repeatedly is read less often. */
    function observeWithRetry(key:String):Void {
        var retry = null;
        for (entry in readRetries) if (entry.key == key) retry = entry;
        if (retry != null && flash.Lib.getTimer() < retry.after) return;
        try {
            observe(key);
            if (retry != null) readRetries = [for (entry in readRetries) if (entry.key != key) entry];
        } catch (_:Dynamic) {
            if (retry == null) { retry = {key:key, failures:0, after:0.0}; readRetries.push(retry); }
            retry.failures = Std.int(Math.min(5, retry.failures + 1));
            retry.after = flash.Lib.getTimer() + TextChatBridgeRead.retryDelay(retry.failures);
        }
    }
    function connect():Void {
        var next = findManager();
        if (disposed || next == manager) return;
        detach();
        manager = next;
        subscribe("MenuStackData");
        subscribe("AccountInfoData");
        for (key in TextChatBridgeState.KEYS) subscribe(key);
    }
    function sample():Void {
        state.beginSample();
        step = "MenuStackData";
        observe(step);
        step = "AccountInfoData";
        observe(step);
        for (key in TextChatBridgeState.KEYS) observeWithRetry(key);
    }
    function findExtender():Void {
        var now = flash.Lib.getTimer();
        if (api != null || now < nextDiscovery) return;
        nextDiscovery = now + 5000;
        api = TextChatBridgeStorage.discover(this);
    }
    function tick(_:TimerEvent):Void {
        if (disposed || tickBusy) return;
        tickBusy = true;
        try { tickOnce(); } catch (error:Dynamic) { explain(Std.string(error)); }
        tickBusy = false;
    }
    /** The game shows no script error, so the file tells why it has no data. */
    function explain(reason:String):Void {
        if (!disposed && api != null) try { exporter.explain(step + ": " + reason, api.save); } catch (_:Dynamic) {}
    }
    function tickOnce():Void {
        if (!textChatServerBridgeMarker && competingMod()) return;
        textChatServerBridgeMarker = true;
        findExtender();
        if (api == null) return;
        step = "connect";
        connect();
        if (manager == null) { explain("no HUD data"); return; }
        step = "sample";
        sample();
        if (disposed) return;
        try { state.worldId = api.worldId(); } catch (_:Dynamic) {}
        step = "document";
        var document = state.document(displayName, accountId);
        if (document == null) { explain(state.inWorld() ? "no own name" : "not in a world"); return; }
        step = "write";
        exporter.write(document, api.save);
    }
    function removed(_:Event):Void {
        disposed = true;
        textChatServerBridgeMarker = false;
        if (timer != null) { timer.stop(); timer.removeEventListener(TimerEvent.TIMER, tick); }
        removeEventListener(Event.ADDED_TO_STAGE, start);
        removeEventListener(Event.REMOVED_FROM_STAGE, removed);
        detach();
        manager = null;
        api = null;
    }
}
