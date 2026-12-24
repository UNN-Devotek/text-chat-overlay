class TextChatBridgeStorage {
    public var provider(default, null):String;
    var extender:Dynamic;
    var root:Dynamic;
    var environment:String;
    var storageName:String;
    function new(provider:String, extender:Dynamic, root:Dynamic, environment:String) {
        this.provider = provider; this.extender = extender; this.root = root; this.environment = environment;
        storageName = "textchatserverbridge-" + environment;
    }
    static function field(value:Dynamic, key:String):Dynamic return TextChatRoster.field(value, key);
    static function callable(value:Dynamic, key:String):Bool return Reflect.isFunction(field(value, key));
    static function versionAtLeast(value:Dynamic, major:Int, minor:Int, patch:Int):Bool {
        var parts = Std.string(value == null ? "" : value).split(".");
        if (parts.length < 3) return false;
        var current = [Std.parseInt(parts[0]), Std.parseInt(parts[1]), Std.parseInt(parts[2])];
        if (current[0] == null || current[1] == null || current[2] == null) return false;
        if (current[0] != major) return current[0] > major;
        if (current[1] != minor) return current[1] > minor;
        return current[2] >= patch;
    }
    static function xscalStorageSupported(root:Dynamic):Bool {
        var version = field(root, "version");
        if (field(version, "runtime") != "xScal") return false;
        var storage = field(root, "modStorage");
        if (!callable(storage, "save")) return false;
        return versionAtLeast(field(version, "value"), 0, 2, 17) && callable(storage, "load");
    }
    public static function xscal(root:Dynamic, environment:String):TextChatBridgeStorage {
        if (!xscalStorageSupported(root)) return null;
        return new TextChatBridgeStorage("xscal", root, field(root, "modStorage"), environment);
    }
    public static function zfe(root:Dynamic, environment:String):TextChatBridgeStorage {
        if (!callable(root, "call")) return null;
        try {
            var response:Dynamic = root.call("getRuntimeInfo", "{}");
            // The generic JSON parser raises native error E1014 in GFx.
            var info:Dynamic = TextChatJson.parse(Std.string(response));
            if (info == null) { return null; }
            if (field(info, "success") != true) return null;
            var capabilities:Dynamic = field(info, "capabilities");
            if (!Std.isOfType(capabilities, Array)) return null;
            var supported = false;
            for (capability in (cast capabilities:Array<Dynamic>)) if (capability == "zfe-storage-v1") supported = true;
            if (supported) { return new TextChatBridgeStorage("zfe", root, root, environment); }
        } catch (error:Dynamic) { }
        return null;
    }
    static function probe(root:Dynamic, key:String, environment:String):TextChatBridgeStorage {
        if (!callable(root, "call")) return null;
        var api:TextChatBridgeStorage = null;
        // Catches GFx method-entry verification errors that zfe() cannot catch itself.
        try { api = zfe(root, environment); }
        catch (error:Dynamic) { }
        return api;
    }
    public static function discover(scope:Dynamic, environment:String):TextChatBridgeStorage {
        var scopes:Array<Dynamic> = [];
        var current = scope;
        for (_ in 0...16) {
            if (current == null) break;
            scopes.push(current); current = field(current, "parent");
        }
        // A loaded movie's root may be outside its parent chain.
        var movieRoot = field(scope, "root");
        if (movieRoot != null && scopes.indexOf(movieRoot) < 0) scopes.push(movieRoot);
        #if flash
        var stage:Dynamic = field(scope, "stage");
        if (stage != null) {
            scopes.push(stage);
            // Never create __SFCodeObj: a placeholder changes other mods' callback and hotkey setup.
            for (i in 0...Std.int(Math.min(32, stage.numChildren))) scopes.push(stage.getChildAt(i));
        }
        // Reading an absent AVM2 global throws.
        try { scopes.push({__SFCodeObj:untyped __global__["__SFCodeObj"]}); } catch (_:Dynamic) {}
        try { scopes.push({__ZFE:untyped __global__["__ZFE"]}); } catch (_:Dynamic) {}
        try { scopes.push({ZFECodeObj:untyped __global__["ZFECodeObj"]}); } catch (_:Dynamic) {}
        try { scopes.push({BRG_OBJ:untyped __global__["BRG_OBJ"]}); } catch (_:Dynamic) {}
        #end
        var xscalRoot:Dynamic = null;
        for (item in scopes) {
            var candidate = field(item, "__SFCodeObj");
            if (xscalStorageSupported(candidate)) {
                xscalRoot = candidate;
                break;
            }
        }
        var zfeApi:TextChatBridgeStorage = null;
        for (item in scopes) for (key in ["__ZFE", "ZFECodeObj", "__SFCodeObj"]) {
            if (zfeApi == null) {
                var candidate = field(item, key);
                // Never send ZFE calls to an xScal object.
                if (candidate == xscalRoot) continue;
                var api = probe(candidate, key, environment);
                if (api != null) { zfeApi = api; }
            }
        }
        for (item in scopes) {
            if (zfeApi == null) {
                var api = probe(field(item, "BRG_OBJ"), "BRG_OBJ", environment);
                if (api != null) { zfeApi = api; }
            }
        }
        // Two extenders compete for DXGI and input, so select neither.
        if (xscalRoot != null && zfeApi != null) return null;
        if (xscalRoot != null) {
            var xapi = xscal(xscalRoot, environment);
            if (xapi != null) { return xapi; }
            return null;
        }
        return zfeApi;
    }
    /** 16 hexadecimal digits. Empty outside a world and with an extender that cannot tell. */
    public function worldId():String {
        if (provider != "xscal") return "";
        var world = TextChatJson.parse(Std.string(extender.call("Server.GetWorldId")));
        var id = field(world, "worldId");
        return field(world, "inWorld") == true && Std.isOfType(id, String) && id.length == 16 ? id : "";
    }
    public function save(document:String):Bool {
        if (haxe.io.Bytes.ofString(document).length > 8192) return false;
        try {
            if (provider == "xscal") {
                var fn = field(root, "save");
                return Reflect.callMethod(root, fn, [storageName, document]) == true;
            }
            var result:Dynamic = TextChatJson.parse(Std.string(root.call("writeStorage", haxe.Json.stringify({
                vendor:"TextChatServerBridge", path:environment + "-state.json", text:document
            }))));
            return field(result, "success") == true && field(result, "status") == "saved";
        } catch (_:Dynamic) { return false; }
    }
}
