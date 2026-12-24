private typedef TextChatList = {names:Array<String>, at:Float};

class TextChatBridgeExport {
    public static inline var VERSION:String = "1.0.0";
    public var sequence(default, null):Int = 0;
    public var observationSequence(default, null):Int = 0;
    public var lastSuccess(default, null):Bool = false;
    var sessionId:String;
    var environment:String;
    var lastAttempt:Float = -5000;
    var lastSaved:Float = -5000;
    var lastKey:String = "";
    var lastSavedObservationSequence:Int = 0;
    var activeSaves:Int = 0;
    var lastObservation:String = "";
    var world:String = "";
    var ownName:String = "";
    var ownId:String = "";
    var worldId:String = "";
    var wanted:Bool = false;
    var server:TextChatList;
    var party:TextChatList;
    var nearby:TextChatList;
    var holding:Bool = false;
    var clock:Void->Float;

    public function new(sessionId:String, environment:String, clock:Void->Float = null) {
        this.sessionId = sessionId; this.environment = environment; this.clock = clock;
        #if flash
        if (this.clock == null) this.clock = function() return flash.Lib.getTimer();
        #end
    }

    public function update(now:Float, state:TextChatBridgeState, own:String, id:String, provider:String,
        save:String->Bool, inactive:Bool = false):Bool {
        holding = state.holding(now);
        if (inactive || !state.fresh(now) || (holding && world != state.session.requestId)) {
            server = null;
        } else if (!holding) {
            ownName = own.substr(0, 64);
            ownId = id;
            worldId = state.worldId;
            wanted = state.wanted;
            server = ownName == "" ? null : state.list(state.rosterSource(now), now, ownName);
            party = state.list("PartyMenuList", now, ownName);
            nearby = state.list("TeamMarkers", now, ownName);
        }
        world = state.session.requestId;
        if (server == null) {
            lastObservation = "";
            if (observationSequence == 0) observationSequence = 1;
        } else if (!holding) recordObservation(now, provider);
        return heartbeat(now, provider, save);
    }

    function recordObservation(now:Float, provider:String):Void {
        if (expired(nearby, now)) nearby = null;
        if (expired(party, now)) party = null;
        if (nearby != null && tooLarge(now, provider)) nearby = null;
        if (party != null && nearby == null && tooLarge(now, provider)) party = null;
        var observation = observed();
        if (observation != lastObservation) {
            observationSequence++;
            lastObservation = observation;
        }
    }

    function observed():String return haxe.Json.stringify([world, worldId, wanted, ownName, ownId, server, party, nearby]);

    static function expired(list:TextChatList, now:Float):Bool
        return list != null && now - list.at >= TextChatBridgeState.SIDE_LIST_LIMIT;

    function tooLarge(now:Float, provider:String):Bool {
        var changed = observed() != lastObservation;
        var next = changed ? observationSequence + 1 : observationSequence;
        return haxe.io.Bytes.ofString(encode(now, provider, "active", next)).length > 8192;
    }

    function oldest():Float {
        if (server == null) return -60000;
        var at = server.at;
        if (party != null) at = Math.min(at, party.at);
        if (nearby != null) at = Math.min(at, nearby.at);
        return at;
    }

    function encode(now:Float, provider:String, mode:String, observation:Int):String {
        var fresh = mode != "inactive";
        var document:Dynamic = {schemaVersion:2, environment:environment, provider:provider,
            build:VERSION, sessionId:sessionId, worldGeneration:world,
            worldId:fresh ? worldId : "", wanted:fresh && wanted,
            sequence:sequence + 1, observationSequence:observation,
            observationAgeMs:Std.int(Math.min(60000, Math.max(0, now - oldest()))),
            state:mode, ownName:fresh ? ownName : "", ownId:fresh ? ownId : ""};
        // The JSON writer of the game writes null as {}.
        if (fresh) document.server = server.names;
        if (fresh && party != null) document.party = party.names;
        if (fresh && nearby != null) document.nearby = nearby.names;
        return haxe.Json.stringify(document);
    }

    function writeKey(mode:String, fresh:Bool):String {
        return fresh ? haxe.Json.stringify([mode, world, worldId, wanted, ownName, ownId, server.names, party == null ? null : party.names, nearby == null])
            : "inactive:" + world;
    }

    public function heartbeat(now:Float, provider:String, save:String->Bool):Bool {
        if (world == "" || now - lastAttempt < 1000) return false;
        var fresh = server != null && now - server.at < 30000;
        if (fresh && (expired(party, now) || expired(nearby, now))) recordObservation(now, provider);
        // The cursor can hold only an observation previously published as active.
        var pinned = fresh && holding && observationSequence > lastSavedObservationSequence;
        var mode = !fresh ? "inactive" : holding && !pinned ? "holding" : "active";
        var key = writeKey(mode, fresh);
        // The reader accepts a movie only after its second active write.
        var confirming = mode == "active" && activeSaves == 1;
        if (key == lastKey && now - lastSaved < 5000 && !pinned && !confirming) return false;
        var document = encode(now, provider, mode, observationSequence);
        if (haxe.io.Bytes.ofString(document).length > 8192) {
            if (mode == "holding") return false;
            recordObservation(now, provider);
            document = encode(now, provider, mode, observationSequence);
            key = writeKey(mode, fresh);
        }
        lastAttempt = now;
        sequence++;
        lastSuccess = save(document);
        // A synchronous extender write can stall the HUD.
        if (clock != null) lastAttempt = Math.max(now, clock());
        if (lastSuccess) {
            lastSaved = lastAttempt; lastKey = key;
            if (fresh) lastSavedObservationSequence = observationSequence;
            if (mode == "active") activeSaves++;
        }
        return true;
    }
}
