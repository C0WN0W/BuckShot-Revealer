class_name ShellSpawner extends Node

@export var dialogue : Dialogue
@export var anim_compartment : AnimationPlayer
@export var roundManager : RoundManager
@export var camera : CameraManager
@export var shellInstance : PackedScene
@export var shellLocationArray : Array[Vector3]
@export var spawnParent : Node3D
@export var healthCounter : HealthCounter
@export var soundArray_latchOpen : Array[AudioStream]
@export var speaker_latchOpen : AudioStreamPlayer2D
@export var speaker_audioIndicator : AudioStreamPlayer2D
@export var soundArray_indicators : Array[AudioStream]
@export var ai : DealerIntelligence

var spawnedShell
var locationIndex
var tempSequence : Array[String]
var sequenceArray : Array[String]
var shellBranch : ShellClass
var spawnedShellObjectArray = []

# ================== TCP Server ==================
const TCP_BIND : String = "127.0.0.1"
const TCP_PORTS : Array = [29000, 29001]
const TCP_MAX_CLIENTS : int = 16
const TCP_MAX_LINE : int = 65536
const TCP_READ_CHUNK : int = 4096

var tcp_server := TCPServer.new()
var tcp_clients : Dictionary = {}   #id -> {"peer": StreamPeerTCP, "buf": String}
var tcp_next_id : int = 1
var tcp_port : int = -1
var tcp_last_payload : Dictionary = {}

func _ready():
	StartTcpServer()

func _exit_tree():
	StopTcpServer()

func _process(_delta):
	PumpTcp()

var skipDialoguePresented = false

func MainShellRoutine():
	if (roundManager.playerData.currentBatchIndex != 0):
		roundManager.shellLoadingSpedUp = true
	#CLEAR PREVIOUS SHELL SEQUENCE ARRAY
	sequenceArray = []
	#CHECK IF CONSOLE TEXT EXISTS. SHOW CONSOLE TEXT
	
	#INITIAL CAMERA SOCKET. HEALTH COUNTER FUNCTIONALITY
	if (roundManager.roundArray[roundManager.currentRound].bootingUpCounter):
		camera.BeginLerp("health counter")
		await get_tree().create_timer(.5, false).timeout
		healthCounter.Bootup()
		await get_tree().create_timer(1.4, false).timeout
	#await get_tree().create_timer(2, false).timeout #NEW
	camera.BeginLerp("shell compartment")
	await get_tree().create_timer(.5, false).timeout
	#SHELL SPAWNING
	var temp_nr = roundManager.roundArray[roundManager.currentRound].amountBlank + roundManager.roundArray[roundManager.currentRound].amountLive
	var temp_live = roundManager.roundArray[roundManager.currentRound].amountLive
	var temp_blank = roundManager.roundArray[roundManager.currentRound].amountBlank
	var temp_shuf = roundManager.roundArray[roundManager.currentRound].shufflingArray
	SpawnShells(temp_nr, temp_live, temp_blank, temp_shuf)
	seq = sequenceArray
	anim_compartment.play("show shells")
	PlayLatchSound()
	PlayAudioIndicators()
	await get_tree().create_timer(1, false).timeout
	roundManager.ignoring = false
	#DIALOGUE
	var text_lives
	var text_blanks
	if (temp_live == 1): text_lives = tr("LIVEROUND") % str(temp_live)
	else: text_lives = tr("LIVEROUNDS") % str(temp_live)
	if (temp_blank == 1): text_blanks = tr("BLANKROUND") % str(temp_blank)
	else: text_blanks = tr("BLANKROUNDS") % str(temp_blank)
	var finalstring : String
	#finalstring = str(temp_live) + " " + text_lives + " " + str(temp_blank) + " " + text_blanks
	finalstring = text_lives + " " + text_blanks
	var maindur = 1.3
	if (roundManager.playerData.currentBatchIndex == 2):
		roundManager.playerData.skippingShellDescription = true
	if (!roundManager.playerData.skippingShellDescription): 
		if (CheckBackdropScaling()): dialogue.scaling = true
		dialogue.ShowText_Forever(finalstring)
	if (roundManager.playerData.skippingShellDescription && !skipDialoguePresented):
		dialogue.ShowText_Forever(tr("DRILL"))
		maindur = 2.5
		skipDialoguePresented = true
	if(!roundManager.playerData.skippingShellDescription): await get_tree().create_timer(2.5, false).timeout
	else: await get_tree().create_timer(maindur, false).timeout
	dialogue.HideText()
	#HIDE SHELLS
	anim_compartment.play("hide shells")
	PlayLatchSound()
	if(roundManager.shellLoadingSpedUp): await get_tree().create_timer(.2, false).timeout
	else: await get_tree().create_timer(.5, false).timeout
	#CHECK IF INSERTING INTO CHAMBER IN RANDOM ORDER.
	if (roundManager.roundArray[roundManager.currentRound].insertingInRandomOrder):
		sequenceArray.shuffle()
		sequenceArray.shuffle()
	roundManager.LoadShells()
	return
	pass

func CheckBackdropScaling():
	var curloc = TranslationServer.get_locale()
	var localesToScale = ["FR", "IT", "DE", "ES", "ES LATAM", "BR", "PT"]
	for l in localesToScale:
		if (curloc == l):
			return true
	return false

func SpawnShells(numberOfShells : int, numberOfLives : int, numberOfBlanks : int, shufflingArray : bool):
	#DELETE PREVIOUS SHELLS
	for i in range(spawnedShellObjectArray.size()):
		spawnedShellObjectArray[i].queue_free()
	spawnedShellObjectArray = []
	
	#SETUP SHELL ARRAY
	sequenceArray = []
	tempSequence = []
	ai.sequenceArray_knownShell = []
	for i in range(numberOfLives):
		tempSequence.append("live")
	for i in range(numberOfBlanks):
		tempSequence.append("blank")
	if (shufflingArray):
		tempSequence.shuffle()
	for i in range(tempSequence.size()):
		sequenceArray.append(tempSequence[i])
		ai.sequenceArray_knownShell.append(false)
		pass
	
	locationIndex = 0
	#SPAWN SHELLS
	for i in range(numberOfShells):
		spawnedShell = shellInstance.instantiate()
		shellBranch = spawnedShell.get_child(0)
		if (sequenceArray[i] == "live"): shellBranch.isLive = true
		else: shellBranch.isLive = false
		shellBranch.ApplyStatus()
		spawnParent.add_child(spawnedShell)
		spawnedShell.transform.origin = shellLocationArray[locationIndex]
		spawnedShell.rotation_degrees = Vector3(-90, -90, 180)
		spawnedShellObjectArray.append(spawnedShell)
		locationIndex += 1
		pass
	pass

var tog = false
func PlayLatchSound():
	tog = !tog
	if (tog): speaker_latchOpen.stream = soundArray_latchOpen[0]
	else: speaker_latchOpen.stream = soundArray_latchOpen[1]
	speaker_latchOpen.play()

var seq = []
func PlayAudioIndicators():
	await get_tree().create_timer(.37, false).timeout
	for i in range(seq.size()):
		if (seq[i] == "blank"): speaker_audioIndicator.stream = soundArray_indicators[0]
		else: speaker_audioIndicator.stream = soundArray_indicators[1]
		speaker_audioIndicator.play()
		await get_tree().create_timer(.07, false).timeout

# ============================ TCP Server ============================

func StartTcpServer() -> void:
	if tcp_server.is_listening():
		return
	for p in TCP_PORTS:
		var port : int = int(p)
		var err : int = tcp_server.listen(port, TCP_BIND)
		if err == OK:
			tcp_port = port
			print("[ShellSpawner] TCP listening on %s:%d" % [TCP_BIND, tcp_port])
			return
		tcp_server.stop()
		push_warning("[ShellSpawner] listen %d failed (err=%d)" % [port, err])
	push_error("[ShellSpawner] TCP server could not bind any port")

func StopTcpServer() -> void:
	for id in tcp_clients.keys():
		DropClient(int(id))
	if tcp_server.is_listening():
		tcp_server.stop()
	tcp_port = -1

func PumpTcp() -> void:
	if tcp_server.is_listening():
		while tcp_server.is_connection_available():
			var peer : StreamPeerTCP = tcp_server.take_connection()
			if peer == null:
				break
			if tcp_clients.size() >= TCP_MAX_CLIENTS:
				peer.disconnect_from_host()
				continue
			peer.set_no_delay(true)
			var id : int = tcp_next_id
			tcp_next_id += 1
			tcp_clients[id] = {"peer": peer, "buf": ""}
			print("[ShellSpawner] client %d connected from %s:%d" % [id, peer.get_connected_host(), peer.get_connected_port()])
			SendJson(id, {"type": "hello", "v": 1, "id": id, "port": tcp_port, "mode": "sp"})
			if not tcp_last_payload.is_empty():
				SendJson(id, tcp_last_payload)

	for id in tcp_clients.keys():
		PollClient(int(id))

func PollClient(id : int) -> void:
	if not tcp_clients.has(id):
		return
	var c : Dictionary = tcp_clients[id]
	var peer : StreamPeerTCP = c["peer"]
	peer.poll()
	if peer.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		DropClient(id)
		return

	var avail : int = peer.get_available_bytes()
	while avail > 0:
		var res : Array = peer.get_partial_data(mini(avail, TCP_READ_CHUNK))
		if res[0] != OK:
			DropClient(id)
			return
		var chunk : PackedByteArray = res[1]
		if chunk.is_empty():
			break
		c["buf"] = String(c["buf"]) + chunk.get_string_from_utf8()
		avail -= chunk.size()
		if String(c["buf"]).length() > TCP_MAX_LINE:
			push_warning("[ShellSpawner] client %d line too long, dropped" % id)
			DropClient(id)
			return

	var buf : String = String(c["buf"])
	var nl : int = buf.find("\n")
	while nl != -1:
		var line : String = buf.substr(0, nl).strip_edges()
		buf = buf.substr(nl + 1)
		if not line.is_empty():
			HandleLine(id, line)
		nl = buf.find("\n")
	c["buf"] = buf

func HandleLine(id : int, line : String) -> void:
	if line == "ping":
		SendJson(id, {"type": "pong", "ts": Time.get_ticks_msec()})
		return
	if line == "seq" or line == "state":
		if tcp_last_payload.is_empty():
			SendJson(id, BuildPayload(""))
		else:
			SendJson(id, tcp_last_payload)
		return
	var parsed = JSON.parse_string(line)
	if parsed is Dictionary and parsed.has("cmd"):
		if str(parsed["cmd"]) == "seq" or str(parsed["cmd"]) == "state":
			SendJson(id, tcp_last_payload)
		elif str(parsed["cmd"]) == "ping":
			SendJson(id, {"type": "pong", "ts": Time.get_ticks_msec()})

func SendJson(id : int, obj : Dictionary) -> bool:
	return SendLine(id, JSON.stringify(obj))

func SendLine(id : int, text : String) -> bool:
	if not tcp_clients.has(id):
		return false
	var peer : StreamPeerTCP = tcp_clients[id]["peer"]
	peer.poll()
	if peer.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		DropClient(id)
		return false
	var out : String = text
	if not out.ends_with("\n"):
		out += "\n"
	if peer.put_data(out.to_utf8_buffer()) != OK:
		DropClient(id)
		return false
	return true

func DropClient(id : int) -> void:
	if not tcp_clients.has(id):
		return
	var peer : StreamPeerTCP = tcp_clients[id]["peer"]
	if peer != null and peer.get_status() == StreamPeerTCP.STATUS_CONNECTED:
		peer.disconnect_from_host()
	tcp_clients.erase(id)

func BuildPayload(bits : String) -> Dictionary:
	var live : int = bits.count("1")
	var snapshot : Array = []
	for s in sequenceArray:
		snapshot.append(String(s))
	return {
		"type": "shells",
		"seq": bits,
		"array": snapshot,
		"count": bits.length(),
		"live": live,
		"blank": bits.length() - live,
		"ts": int(Time.get_unix_time_from_system() * 1000.0),
	}

func PushShellSequence(bits : String) -> void:
	var payload : Dictionary = BuildPayload(bits)
	tcp_last_payload = payload
	var sent : int = 0
	for id in tcp_clients.keys():
		if SendJson(int(id), payload):
			sent += 1
	print("[ShellSpawner] push %s -> %d client(s)" % [bits, sent])

# ============================== Inputs ==============================
const UPLOAD_KEY : Key = KEY_Q

func _input(event):
	if event is InputEventKey:
		var k : InputEventKey = event
		if k.pressed and not k.echo and (k.physical_keycode == UPLOAD_KEY or k.keycode == UPLOAD_KEY):
			UploadShellSequence()
			get_viewport().set_input_as_handled()

func UploadShellSequence() -> void:
	var bits : String = ""
	for shell in sequenceArray:
		if (shell == "live"): bits += "1"
		else: bits += "0"
	PushShellSequence(bits)
