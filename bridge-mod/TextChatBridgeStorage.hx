class TextChatBridgeStorage {
    var extender:Dynamic;
    /** Null for ZFE. */
    var modStorage:Dynamic;
    function new(extender:Dynamic, modStorage:Dynamic = null) { this.extender = extender; this.modStorage = modStorage; }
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
    static function isXscal(root:Dynamic):Bool return field(field(root, "version"), "runtime") == "xScal";
    public static function xscal(root:Dynamic):TextChatBridgeStorage {
        var storage = field(root, "modStorage");
        if (!isXscal(root) || !callable(storage, "save")) return null;
        return versionAtLeast(field(field(root, "version"), "value"), 0, 2, 17) ? new TextChatBridgeStorage(root, storage) : null;
    }
    public static function zfe(root:Dynamic):TextChatBridgeStorage {
        // Never send ZFE calls to an xScal object.
        if (isXscal(root) || !callable(root, "call")) return null;
        try {
            var response:Dynamic = root.call("getRuntimeInfo", "{}");
            // The generic JSON parser raises native error E1014 in GFx.
            var info:Dynamic = TextChatJson.parse(Std.string(response));
            if (field(info, "success") != true) return null;
            var capabilities:Dynamic = field(info, "capabilities");
            if (!Std.isOfType(capabilities, Array)) return null;
            var supported = false;
            for (capability in (cast capabilities:Array<Dynamic>)) if (capability == "zfe-storage-v1") supported = true;
            if (supported) return new TextChatBridgeStorage(root);
        } catch (error:Dynamic) { }
        return null;
    }
    static function probe(root:Dynamic):TextChatBridgeStorage {
        // Catches GFx method-entry verification errors that zfe() cannot catch itself.
        try { return zfe(root); } catch (_:Dynamic) { return null; }
    }
    public static function discover(scope:Dynamic):TextChatBridgeStorage {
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
        for (item in scopes) {
            var api = xscal(field(item, "__SFCodeObj"));
            if (api != null) return api;
        }
        for (key in ["__ZFE", "ZFECodeObj", "__SFCodeObj", "BRG_OBJ"]) for (item in scopes) {
            var api = probe(field(item, key));
            if (api != null) return api;
        }
        return null;
    }
    public function world():Dynamic {
        if (modStorage == null) return null;
        var world = TextChatJson.parse(Std.string(extender.call("Server.GetWorldId")));
        var id = field(world, "worldId");
        if (field(world, "inWorld") != true || !Std.isOfType(id, String) || id.length != 16) return null;
        var worldType = field(world, "worldType");
        var worldRegion = field(world, "worldRegion");
        var isOwner = field(world, "isOwner");
        var details:Dynamic = null;
        if (unsigned(worldType) && unsigned(worldRegion) && Std.isOfType(isOwner, Bool))
            details = {worldType:worldType, worldRegion:worldRegion, isOwner:isOwner};
        return {id:id, details:details};
    }
    static function unsigned(value:Dynamic):Bool {
        return Std.isOfType(value, Float) && value >= 0 && value == Math.ffloor(value);
    }
    public function save(document:String):Bool {
        try {
            if (modStorage != null)
                return Reflect.callMethod(modStorage, field(modStorage, "save"), ["textchatbridge", document]) == true;
            var result:Dynamic = TextChatJson.parse(Std.string(extender.call("writeStorage", haxe.Json.stringify({
                vendor:"TextChatServerBridge", path:"state.json", text:document
            }))));
            return field(result, "success") == true && field(result, "status") == "saved";
        } catch (_:Dynamic) { return false; }
    }
}
