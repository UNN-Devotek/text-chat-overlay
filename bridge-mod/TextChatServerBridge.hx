import flash.display.MovieClip;
import flash.display.DisplayObjectContainer;
import flash.events.Event;
import flash.events.TimerEvent;
import flash.utils.Timer;

class TextChatServerBridge extends MovieClip {
    public static inline var VERSION:String = TextChatBridgeExport.VERSION;
    public var textChatServerBridgeMarker:Bool = false;
    var api:TextChatBridgeStorage = null;
    var exporter:TextChatBridgeExport;
    var movieSession:String;
    static inline var ENVIRONMENT:String = #if bridge_dev "dev" #else "prod" #end;
    var manager:Dynamic = null;
    var timer:Timer;
    var state:TextChatBridgeState;
    var rosterReader:TextChatHudRosterReader = new TextChatHudRosterReader();
    var callbacks:Array<{key:String, callback:Dynamic}> = [];
    var disposed:Bool = false;
    var displayName:String = "";
    var accountId:String = "";
    var nextProvider:Float = 0;
    var nextWorld:Float = 0;
    var tickBusy:Bool = false;
    var identityChanged:Bool = false;
    var pushes:Array<{key:String, provider:Dynamic, at:Float}> = [];
    var readRetries:Array<{key:String, failures:Int, after:Float}> = [];
    static var KEYS:Array<String> = ["PlayerListData", "PartyMenuList", "TeamMarkers", "MapMenuData", "PublicTeamsData", "CharacterInfoData"];

    public function new() {
        super();
        mouseEnabled = false;
        mouseChildren = false;
        state = new TextChatBridgeState(function() return Std.string(flash.Lib.getTimer()) + "-" + Std.string(Std.random(1000000000)));
        movieSession = Std.string(Std.random(1000000000)) + "-" + Std.string(Std.random(1000000000))
            + "-" + Std.string(Std.random(1000000000)) + "-" + Std.string(Std.random(1000000000));
        exporter = new TextChatBridgeExport(movieSession, ENVIRONMENT);
        addEventListener(Event.REMOVED_FROM_STAGE, removed);
        if (stage != null) start(null); else addEventListener(Event.ADDED_TO_STAGE, start);
    }
    static function main():Void { flash.Lib.current.addChild(new TextChatServerBridge()); }
    function start(_:Event):Void {
        removeEventListener(Event.ADDED_TO_STAGE, start);
        timer = new Timer(500);
        timer.addEventListener(TimerEvent.TIMER, tick);
        timer.start();
    }
    static function field(value:Dynamic, key:String):Dynamic { return TextChatRoster.field(value, key); }
    static function text(value:Dynamic):String { return value == null ? "" : Std.string(value); }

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
        rosterReader.clear();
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
            if (entry == null) { entry = {key:key, provider:provider, at:flash.Lib.getTimer()}; pushes.push(entry); }
            else { entry.provider = provider; entry.at = flash.Lib.getTimer(); }
            try { observe(key, true, provider); } catch (_:Dynamic) {}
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
    function observe(key:String, pushed:Bool, provider:Dynamic = null):Void {
        if (disposed || manager == null) return;
        var retry = null;
        for (entry in readRetries) if (entry.key == key) retry = entry;
        if (retry != null && flash.Lib.getTimer() < retry.after) return;

        try {
            observeAttempt(key, pushed, provider);
            if (retry != null) readRetries.remove(retry);
        } catch (error:Dynamic) {
            if (KEYS.indexOf(key) >= 0) {
                if (retry == null) { retry = {key:key, failures:0, after:0.0}; readRetries.push(retry); }
                retry.failures = Std.int(Math.min(5, retry.failures + 1));
                retry.after = flash.Lib.getTimer() + TextChatBridgeRead.retryDelay(retry.failures);
            }
            state.readProblem(key); throw error;
        }
    }
    function observeAttempt(key:String, pushed:Bool, provider:Dynamic):Void {
        var observedAt:Float = flash.Lib.getTimer();
        if (!pushed) {
            var owner = manager;
            provider = owner.GetDataFromClient(key);
            if (disposed || manager != owner) return;
            for (entry in pushes) if (entry.key == key && provider != entry.provider) {
                // The getter's older cache is not fresh evidence, even after the push expires.
                if (observedAt - entry.at >= 30000) { state.readProblem(key); return; }
                provider = entry.provider;
                observedAt = entry.at;
            }
        }
        if (key == "MenuStackData") state.menu(TextChatHudRosterReader.menu(provider));
        else if (key == "AccountInfoData") {
            if (TextChatHudRosterReader.providerReason(provider) != "") return;
            var data = field(provider, "data");
            var name = TextChatIdentity.normalizeDisplayName(TextChatBridgeState.cleanName(text(field(data, "name"))));
            if (name.length == 0) name = TextChatIdentity.normalizeDisplayName(text(field(field(data, "account"), "name")));
            if (name.length > 0 && name != displayName) {
                if (displayName.length > 0) identityChanged = true;
                displayName = name;
            }
            if (name.length > 0) accountId = TextChatIdentity.accountId(field(data, "accountId"));
        } else if (key == "CharacterInfoData") {
            if (TextChatHudRosterReader.providerReason(provider) == "") state.wanted = field(field(provider, "data"), "wanted") == true;
        } else {
            var gate = state.rosterGate();
            if (gate != "") {
                if (pushed) rosterReader.missed(key);
                state.observe(new TextChatHudRosterReader.TextChatRosterObservation(key, observedAt, gate));
                return;
            }
            var observation:TextChatHudRosterReader.TextChatRosterObservation;
            observation = rosterReader.provider(key, provider, displayName, observedAt, pushed);
            state.observe(observation);
        }
    }
    function world(now:Float):Void {
        var next = findManager();
        if (disposed) return;
        if (next != manager) {
            detach(); state.restart(); manager = next;
            if (manager != null) {
                subscribe("MenuStackData"); subscribe("AccountInfoData");
                for (key in KEYS) subscribe(key);
            }
        }
        if (disposed) return;
        if (manager == null) { return; }
        observe("MenuStackData", false);
        if (disposed) return;
        observe("AccountInfoData", false);
        if (disposed) return;
        for (key in KEYS) try { observe(key, false); } catch (_:Dynamic) {}
        if (disposed) return;
        if (identityChanged) { identityChanged = false; state.restart(); rosterReader.clear(); return; }
        state.settle(now);
    }
    function exportState(now:Float, inactive:Bool = false, sampled:Bool = true):Void {
        if (api == null) return;
        var save = api.save;
        if (sampled) try { state.worldId = api.worldId(); } catch (_:Dynamic) { state.worldId = ""; }
        if (sampled) exporter.update(now, state, state.ownName(now, displayName), accountId, api.provider, save, inactive);
        else exporter.heartbeat(now, api.provider, save);
    }
    function tick(_:TimerEvent):Void {
        if (disposed || tickBusy) return;
        tickBusy = true;
        tickOnce();
        tickBusy = false;
    }
    function tickOnce():Void {
        var now = flash.Lib.getTimer();
        var sampled = false;
        try {
            if (now >= nextWorld) {
                nextWorld = now + 2000;
                if (!textChatServerBridgeMarker && competingMod()) return;
                textChatServerBridgeMarker = true;
                world(now);
                if (disposed) return;
                sampled = true;
            }
            if (!textChatServerBridgeMarker) return;
            if (api == null && now >= nextProvider) {
                nextProvider = now + 5000;
                var discovered = TextChatBridgeStorage.discover(this, ENVIRONMENT);
                if (disposed) return;
                api = discovered;
            }
            if (api != null) exportState(now, false, sampled);
        } catch (error:Dynamic) {
        }
    }
    function removed(_:Event):Void { shutdown(); }
    public function shutdown():Void {
        if (disposed) return;
        disposed = true;
        textChatServerBridgeMarker = false;
        try { exportState(flash.Lib.getTimer(), true); } catch (_:Dynamic) {}
        if (timer != null) { timer.stop(); timer.removeEventListener(TimerEvent.TIMER, tick); }
        removeEventListener(Event.ADDED_TO_STAGE, start);
        removeEventListener(Event.REMOVED_FROM_STAGE, removed);
        detach();
        manager = null;
        api = null;
    }
}
