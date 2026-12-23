import TextChatHudRosterReader.TextChatRosterObservation;
import TextChatHudRosterReader.TextChatMenuObservation;

private typedef TextChatSnapshot = {key:String, revision:Int, names:Array<String>, selfName:String, at:Float,
    blocked:Bool, stable:Bool, seen:Bool};

class TextChatBridgeState {
    public var session(default, null):TextChatServerSession = new TextChatServerSession();
    public var inWorld(default, null):Bool = false;
    public var observedAt(default, null):Float = -60000;
    var roster:TextChatRoster = new TextChatRoster();

    static inline var PARTY:String = "PartyMenuList";
    static inline var NEARBY:String = "VoiceChatAreaData";
    // A longer gap may hide a loading screen.
    static inline var SAMPLE_GAP:Float = 10000;
    static inline var CONTINUE_EVERY:Float = 12000;

    var snapshots:Array<TextChatSnapshot> = [];
    var menuSeen:Bool = false;
    var loading:Bool = false;
    var waiting:Bool = false;
    var settledAt:Float = -60000;
    var lastNames:String = "";
    var makeId:Void->String;
    public function new(makeId:Void->String) { this.makeId = makeId; reset(); }
    public function reset():Void {
        session.begin(makeId());
        observedAt = -60000;
        roster = new TextChatRoster();
        waiting = false;
        lastNames = "";
        for (entry in snapshots) entry.blocked = true;
    }

    public function restart():Void { snapshots = []; reset(); }
    public function readProblem(key:String):Void {
        if (key == "MenuStackData") menuSeen = false;
        for (entry in snapshots) if (entry.key == key) entry.seen = false;
    }
    public function menu(observation:TextChatMenuObservation):Void {
        loading = observation.loading;
        menuSeen = observation.allowed && !loading;
        if (loading || !observation.allowed) for (entry in snapshots) {
            entry.stable = false;
            if (entry.key == NEARBY) entry.blocked = true;
        }
        if (observation.allowed && loading) return;
        if (!observation.allowed && inWorld) reset();
        inWorld = observation.allowed;
    }
    public function observe(observation:TextChatRosterObservation):Void {
        var key = observation.key;
        if (!inWorld) { return; }
        if (loading) { return; }
        if (observation.reason != "") { readProblem(key); return; }
        var previous = null;
        for (entry in snapshots) if (entry.key == key) previous = entry;
        if (previous != null && previous.blocked && previous.revision == observation.revision) {
            return;
        }
        var names = observation.names.copy();
        // The reader returns the original time for an unchanged cache.
        var reread = previous != null && !previous.blocked && previous.revision == observation.revision
            && observation.at <= previous.at;
        if (previous == null) {
            previous = {key:key, revision:observation.revision, names:names, selfName:observation.selfName, at:observation.at, blocked:false, stable:false, seen:false};
            snapshots.push(previous);
        } else if (!reread) {
            previous.revision = observation.revision; previous.names = names;
            previous.selfName = observation.selfName; previous.at = observation.at; previous.blocked = false;
            previous.stable = true;
        }
        previous.seen = true;
        if (auxiliary(key) || key == "TeamMarkers") return;
        if (!reread) roster.replace(key, names, observation.at);
        observedAt = Math.max(observedAt, observation.at);
    }
    public function rosterGate():String return !inWorld ? "world gate" : loading ? "loading" : "";
    public static function cleanName(name:String):String return TextChatHudRosterReader.cleanName(name);
    public function fresh(now:Float):Bool { return inWorld && now - observedAt < 30000; }
    public function names(now:Float):Array<String> { return roster.sessionNames(now, 30000, lastNames); }

    public function rosterSelfName(now:Float, fallback:String):String {
        var source = roster.sessionSource(now, 30000, lastNames);
        for (entry in snapshots) if (!entry.blocked && now - entry.at < 30000
                && entry.key == source && entry.selfName.length > 0) return entry.selfName;
        for (entry in snapshots) if (!entry.blocked && now - entry.at < 30000 && entry.selfName.length > 0) return entry.selfName;
        return cleanName(fallback);
    }
    public function rosterSource(now:Float):String {
        var source = roster.sessionSource(now, 30000, lastNames);
        return source.length > 0 ? source : "none";
    }
    static function auxiliary(key:String):Bool {
        return key == PARTY || key == NEARBY;
    }

    public function list(key:String, now:Float, own:String):{names:Array<String>, at:Float} {
        for (entry in snapshots) if (entry.key == key && !entry.blocked && now - entry.at < 30000) {
            var names:Array<String> = [];
            var normalized:Array<String> = [own.toLowerCase()];
            for (name in entry.names) if (normalized.indexOf(name.toLowerCase()) < 0 && names.length < 24) {
                normalized.push(name.toLowerCase());
                names.push(name);
            }
            return {names:names, at:entry.at};
        }
        return null;
    }

    // The HUD publishes only changes. A first read may belong to an earlier world, but a party spans worlds.
    function continueEvidence(now:Float):Void {
        if (!inWorld || loading || !menuSeen) return;
        var source = waiting ? "" : roster.sessionSource(now, 30000, lastNames);
        for (entry in snapshots) {
            if (entry.blocked || !entry.seen || now - entry.at < CONTINUE_EVERY) continue;
            var sameWorld = source != "" && entry.stable && now - entry.at < 30000;
            if (entry.key != PARTY && !(sameWorld && (entry.key == source || entry.key == NEARBY))) continue;
            entry.at = now;
            if (entry.key != source) continue;
            roster.replace(entry.key, entry.names, now);
            if (now > observedAt) observedAt = now;
        }
    }

    function rebind(now:Float, source:String):Void {
        var retained = [for (entry in snapshots) if (!entry.blocked && (entry.key == PARTY
            || now - entry.at < 30000 && (entry.key == source || entry.key == NEARBY && entry.stable))) entry];
        reset();
        for (entry in retained) {
            entry.blocked = false;
            if (entry.key != source) continue;
            roster.replace(entry.key, entry.names, entry.at);
            observedAt = Math.max(observedAt, entry.at);
        }
    }

    public function settle(now:Float):Void {
        if (now - settledAt > SAMPLE_GAP) for (entry in snapshots) entry.stable = false;
        settledAt = now;
        continueEvidence(now);
        menuSeen = false;
        for (entry in snapshots) entry.seen = false;
        waiting = false;
        if (!fresh(now)) {
            if (lastNames.length > 0) rebind(now, "");
            return;
        }
        if (loading) return;
        var current = names(now);
        waiting = roster.waitForRoster(lastNames, current, now, 30000);
        if (waiting) return;
        var namesField = current.join("|");
        if (TextChatCommand.shouldRebindRosterSession(lastNames, namesField))
            rebind(now, roster.sessionSource(now, 30000, lastNames));
        lastNames = namesField;
    }

    public function holding(now:Float):Bool { return fresh(now) && (loading || waiting); }
}
