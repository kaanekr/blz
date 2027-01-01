import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { emit,listen } from "@tauri-apps/api/event";
import {
  Activity,
  FlaskConical,
  Layers,
  Radio,
  Settings,
} from "lucide-react";
import { AugmentAdvisor } from "./components/AugmentAdvisor";
import { CardBadges } from "./components/CardBadges";
import { CoachPanel } from "./components/CoachPanel";
import { coachTopics, parseQuestionReply, questionPrompt, type Turn } from "./engine/coachChat";
import { ItemAdvisor } from "./components/ItemAdvisor";
import { optionalBuys, alternativeItems } from "./engine/items";
import { ReviewButton } from "./components/ReviewButton";
import { ReplayPanel } from "./components/ReplayPanel";
import { appendTick,freezeDecision,type Session } from "./engine/replay";
import { scanSession } from "./engine/scanSession";
import { ReviewLog, matchFrame, itemChoice, cardChoice, type ReviewKind } from "./engine/review";
import { LobbyScout } from "./components/LobbyScout";
import { OverlayView } from "./components/OverlayView";
import { SettingsModal } from "./components/SettingsModal";
import { SimulationPanel } from "./components/SimulationPanel";
import { SpellPanel } from "./components/SpellPanel";
import { ThreatMeter } from "./components/ThreatMeter";
import { TrainingPanel } from "./components/TrainingPanel";
import { AUGMENT_CATALOG, catalogForMode, mergeRemoteCatalog } from "./data/augmentCatalog";
import { OpggData } from "./data/opgg";
import { loadBuildStyle, saveBuildStyle, styleOptions } from "./engine/buildStyles";
import { AbilitySlot, BoundSlotMap, reconcileBoundSlots, setManualBoundSlot } from "./engine/boundSlotState";
import { extractChampionAbilities, AbilityDictionary } from "./services/abilityBridge";
import abilityDictionary from "./data/abilityDictionary.json";
import { recommendLiveV5 } from "./engine/liveV5";
import { rateItem, usesOpgg } from "./engine/items";
import { Decision, advance, buyItem, dealCards, removeItem, startSimulation, whyNotBuy } from "./engine/simulation";
import { CatalogItem, GAME_DATA_VERSION, findItem, canRecommendItem } from "./data/itemCatalog";
import { MOCK_SCENARIOS } from "./data/mockScenarios";
import {
  analyzeEnemyThreats,
  buildCoachRequest,
  buildProfile,
  CoachAdvice,
  listEnemies,
  loadAbilities,
  parseCoachReply,
  recommendSituationalItems,
} from "./engine/recommender";
import {
  SelectionState,
  broadcastSelection,
  exportItemSet,
  fetchOpggData,
  fetchStaticCatalog,
  isTauriRuntime,
  configureScanner,
  listenOverlayState,
  listenScan,
  listenSelection,
  listenTick,
  pollLcuStatus,
  pollLiveGame,
  requestLlmAdvice,
  requestScan,
  scoutLobbyPlayers,
  setOverlayLocked,
  setOverlayAbilities,
  toggleOverlayWindow,
} from "./services/tauriBridge";
import { useTraining } from "./services/training";
import {
  AugmentCatalogEntry,
  BuildStyle,
  GameMode,
  LcuStatus,
  LiveGameSnapshot,
  LlmSettings,
  OcrScanResult,
  PlayerScoutReport,
  RiotApiSettings,
} from "./types/game";

const DEFAULT_LLM_SETTINGS: LlmSettings = {
  enabled: true,
  provider: "agy",
  apiKey: "",
  model: "gemini-4-hydrogen-low",
  baseUrl: "",
};

const DEFAULT_RIOT_SETTINGS: RiotApiSettings = {
  apiKey: "",
  platform: "TR1",
};

const EMPTY_SNAPSHOT: LiveGameSnapshot = {
  connected: false,
  gameMode: "unknown",
  rawGameMode: "",
  gameTime: 0,
  currentGold: 0,
  activeChampion: "",
  activeTeam: "",
  players: [],
  error: null,
};

function loadJsonStorage<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    if (raw) return { ...fallback, ...JSON.parse(raw) };
  } catch {
    // ignore storage errors
  }
  return fallback;
}

export default function App() {
  const view = useMemo(() => {
    const mode = new URLSearchParams(window.location.search).get("mode");
    return mode === "overlay" || mode === "cards" ? mode : "main";
  }, []);

  const [catalog, setCatalog] = useState<AugmentCatalogEntry[]>(AUGMENT_CATALOG);
  const [catalogSource, setCatalogSource] = useState<string>(`yama ${GAME_DATA_VERSION}`);
  const [lcu, setLcu] = useState<LcuStatus | null>(null);
  const [liveSnapshot, setLiveSnapshot] = useState<LiveGameSnapshot | null>(null);

  // Masaüstünde canlı veriyle başlar; tarayıcı önizlemesinde simülasyonla.
  const [useSimulation, setUseSimulation] = useState<boolean>(() => !isTauriRuntime());
  const [scenarioId, setScenarioId] = useState<string>(MOCK_SCENARIOS[0].id);

  const currentScenario = useMemo(
    () => MOCK_SCENARIOS.find((s) => s.id === scenarioId) ?? MOCK_SCENARIOS[0],
    [scenarioId]
  );

  const [simSnapshot, setSimSnapshot] = useState<LiveGameSnapshot>(currentScenario.snapshot);
  const [decisions, setDecisions] = useState<Decision[]>([]);
  const [simMessage, setSimMessage] = useState("");
  const training = useTraining();

  const [boundSlots, setBoundSlots] = useState<BoundSlotMap>({});
  const [offeredIds, setOfferedIds] = useState<number[]>([]);
  const [pickedIds, setPickedIds] = useState<number[]>([]);
  // Boşsa tüm rakipler; doluysa yalnızca seçilen rakiplere göre öneri yapılır.
  const [focusIds, setFocusIds] = useState<string[]>([]);
  const [buildStyle, setBuildStyle] = useState<BuildStyle>("auto");
  const [plan,setPlan]=useState({locked:[] as number[],rejected:[] as number[]});
  const lastMatch = useRef<{ champion: string; gameTime: number } | null>(null);

  const [scanning, setScanning] = useState(false);
  const [autoScan, setAutoScan] = useState(() => localStorage.getItem("blz_auto_scan") !== "0");
  const [scanError, setScanError] = useState<string | null>(null);
  const [cardsOpen, setCardsOpen] = useState(false);
  const [hudLocked, setHudLocked] = useState(false);
  const wasLive = useRef(false);
  const simRef = useRef(useSimulation);
  simRef.current = useSimulation;
  const pollRef = useRef<() => Promise<void>>(async () => {});
  const [lastScan, setLastScan] = useState<OcrScanResult | null>(null);
  const [overlayOpen, setOverlayOpen] = useState(false);
  const [exportMsg, setExportMsg] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [llmSettings, setLlmSettings] = useState<LlmSettings>(() => {
    const saved = loadJsonStorage("blz_llm_settings", DEFAULT_LLM_SETTINGS);
    return saved.provider === "agy" && saved.model === "gemini-4-carbon-low"
      ? {...saved, model: DEFAULT_LLM_SETTINGS.model} : saved;
  });
  const [riotSettings, setRiotSettings] = useState<RiotApiSettings>(() =>
    loadJsonStorage("blz_riot_settings", DEFAULT_RIOT_SETTINGS)
  );
  const [scoutReports, setScoutReports] = useState<PlayerScoutReport[]>([]);
  const [scoutLoading, setScoutLoading] = useState(false);
  const [scoutError, setScoutError] = useState<string | null>(null);
  const [coachAdvice, setCoachAdvice] = useState<CoachAdvice | null>(null);
  const [coachError, setCoachError] = useState("");
  const coachTicket = useRef(0);
  const [conversation,setConversation] = useState<Turn[]>([]);
  const [pendingQuestion,setPendingQuestion] = useState("");
  const [chatEpoch,setChatEpoch] = useState(0);
  useEffect(()=>{if(view==="main")setPlan({locked:[],rejected:[]});},[view,chatEpoch,useSimulation,currentScenario,simSnapshot.activeChampion]);
  const [opgg, setOpgg] = useState<OpggData | null>(null);
  const [archiveError,setArchiveError]=useState("");
  const recording=useRef<{session:Session;last:number;signature:string;serial:number;written:boolean}|undefined>(undefined);
  const [opggStatus, setOpggStatus] = useState("");
  const [llmLoading, setLlmLoading] = useState(false);

  const applySelection = useCallback((next: SelectionState) => {
    setOfferedIds(next.offeredIds);
    setPickedIds(next.pickedIds);
    setFocusIds(next.focusIds);
    setBuildStyle(next.buildStyle);
    setBoundSlots(next.boundSlots ?? {});
  }, []);

  /** Kullanıcı eylemleri buradan geçer: yerel durumu günceller ve diğer pencereye iletir. */
  const updateSelection = useCallback(
    (patch: Partial<SelectionState>) => {
      const next = { offeredIds, pickedIds, focusIds, buildStyle, boundSlots, ...patch };
      applySelection(next);
      // Simülasyon seçimleri canlı maçı izleyen diğer pencereye sızmasın.
      if (!useSimulation) broadcastSelection(next);
    },
    [offeredIds, pickedIds, focusIds, buildStyle, boundSlots, applySelection, useSimulation]
  );

  useEffect(() => {
    if (useSimulation) return;
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void listenSelection(applySelection).then((fn) => {
      if (disposed) fn();
      else cleanup = fn;
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, [applySelection, useSimulation]);

  // Simülasyonda senaryonun seçimleri yüklenir; canlıya geçince senaryo artıkları temizlenir.
  useEffect(() => {
    setOfferedIds(useSimulation ? currentScenario.offeredAugmentIds : []);
    setPickedIds(useSimulation ? currentScenario.pickedAugmentIds : []);
    setFocusIds([]);
    setSimSnapshot(currentScenario.snapshot);
    setDecisions([]);
    setSimMessage("");
    lastMatch.current = null;
    setBoundSlots({});
  }, [currentScenario, useSimulation]);

  // Yeni maç (şampiyon değişti ya da süre geri sardı): önceki maçın eklentileri silinir.
  useEffect(() => {
    if (useSimulation || !liveSnapshot?.connected || !liveSnapshot.activeChampion) return;
    const previous = lastMatch.current;
    const { activeChampion: champion, gameTime } = liveSnapshot;
    if (previous && (previous.champion !== champion || gameTime < previous.gameTime - 30)) {
      setChatEpoch(n=>n+1);
      setOfferedIds([]);
      setPickedIds([]);
      setFocusIds([]);
      setBoundSlots({});
      setCardsOpen(false);
      setLastScan(null);
    }
    lastMatch.current = { champion, gameTime };
  }, [liveSnapshot, useSimulation]);

  // CommunityDragon kataloğundan pakette olmayan yeni eklentileri ekle
  useEffect(() => {
    let active = true;
    fetchStaticCatalog()
      .then((res) => {
        if (!active || res.augments.length === 0) return;
        setCatalog(mergeRemoteCatalog(res.augments));
        setCatalogSource(`${res.source} (${res.version})`);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  // Poll LCU & Live Client Data API every 2.5s
  useEffect(() => {
    let cancelled = false;
    if(view!=="main" && isTauriRuntime()){
      const pending=listen<[LcuStatus|null,LiveGameSnapshot]>("blz:state",({payload:[l,s]})=>{
        if(cancelled)return;
        setLcu(l);setLiveSnapshot(s);
        if(s.plan)setPlan(s.plan);
      });
      return ()=>{cancelled=true;void pending.then(stop=>stop());};
    }
    let polling=false;
    let previous:LiveGameSnapshot|null=null;
    const poll = async () => {
      if(polling||cancelled)return;
      polling=true;
      const data=await Promise.all([pollLcuStatus().catch(()=>null), pollLiveGame()]).catch(()=>null).finally(()=>{polling=false;});
      if(!data)return;
      const [lcuRes,raw]=data;
      if (cancelled) return;
      const liveRes=scanSession(previous,raw,Date.now(),lcuRes?.gameMode);
      previous=liveRes;
      if(lcuRes)setLcu(lcuRes);
      setLiveSnapshot(liveRes);
      // Yalnızca maç başlarken canlıya geçilir; maç sürerken simülasyonu açmak serbesttir.
      if (liveRes.connected && !wasLive.current) setUseSimulation(false);
      wasLive.current = liveRes.connected;
    };
    pollRef.current = poll;
    void poll();
    let stop: (() => void) | undefined;
    void listenTick(() => void poll()).then((fn) => {
      if (cancelled) fn();
      else stop = fn;
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [view]);
  useEffect(()=>{
    if(view==="main"&&isTauriRuntime()&&liveSnapshot)
      void emit("blz:state",[lcu,{...liveSnapshot,plan:useSimulation?{locked:[],rejected:[]}:plan}]);
  },[view,lcu,liveSnapshot,plan,useSimulation]);

  const activeSnapshot: LiveGameSnapshot = useMemo(() => {
    if (useSimulation) return { ...simSnapshot, buildStyle, learned:null,plan };
    if (!liveSnapshot?.connected) return EMPTY_SNAPSHOT;
    // Canlı API Şamata'yı bazen düz ARAM bildirir; istemcideki kuyruk bilgisi daha kesindir.
    const mode =
      lcu?.gameMode === "aram_mayhem" && ["aram", "unknown"].includes(liveSnapshot.gameMode)
        ? lcu.gameMode
        : liveSnapshot.gameMode;
    return { ...liveSnapshot, gameMode: mode, buildStyle, learned:null,plan };
  }, [useSimulation, liveSnapshot, simSnapshot, lcu?.gameMode, buildStyle,plan]);

  const modeCatalog = useMemo(
    () => catalogForMode(catalog, activeSnapshot.gameMode),
    [catalog, activeSnapshot.gameMode]
  );
  const pickedAugments = useMemo(
    () => modeCatalog.filter((a) => pickedIds.includes(a.id)),
    [modeCatalog, pickedIds]
  );

  const enemies = useMemo(() => listEnemies(activeSnapshot), [activeSnapshot]);
  const threats = useMemo(
    () => analyzeEnemyThreats(activeSnapshot, focusIds),
    [activeSnapshot, focusIds]
  );
  const build = useMemo(
    () => buildProfile(activeSnapshot, pickedAugments, threats),
    [activeSnapshot, pickedAugments, threats]
  );
  const { id: champId, name: champName } = build.champ;
  useEffect(() => {
    if (champId > 0) setBuildStyle(loadBuildStyle(champId));
  }, [champId]);

  const handleChangeStyle = (style: BuildStyle) => {
    if (!useSimulation) saveBuildStyle(champId, style);
    updateSelection({ buildStyle: style });
  };
  const handleNextStyle = () => {
    const fitting = styleOptions(build.native);
    const at = fitting.findIndex((o) => o.id === buildStyle);
    handleChangeStyle(fitting[(at + 1) % fitting.length].id);
  };

  const wantsOpgg = usesOpgg(activeSnapshot.gameMode) && champId > 0;
  useEffect(() => {
    setOpgg(null);
    setOpggStatus("");
    if (!wantsOpgg || !isTauriRuntime()) return;
    let stale = false;
    setOpggStatus("OP.GG verisi alınıyor...");
    fetchOpggData(champId, champName)
      .then((data) => {
        if (stale) return;
        setOpgg(data);
        setOpggStatus("OP.GG maç verisi puanlara katıldı");
      })
      .catch(() => {
        if (!stale) setOpggStatus("OP.GG verisi alınamadı; öneriler kurallarla hesaplanıyor");
      });
    return () => {
      stale = true;
    };
  }, [wantsOpgg, champId, champName]);
  const itemRecs = useMemo(
    () => view==="cards"?[]:recommendSituationalItems(activeSnapshot, pickedAugments, threats, opgg),
    [view,activeSnapshot, pickedAugments, threats, opgg]
  );
  const situational = useMemo(() => optionalBuys(activeSnapshot,pickedAugments,threats,itemRecs),
    [activeSnapshot,pickedAugments,threats,itemRecs]);
  const planOptions=useMemo(()=>view==="main"?alternativeItems(activeSnapshot,pickedAugments,threats,[],opgg,200):[],
    [view,activeSnapshot,pickedAugments,threats,opgg]);
  const cardCount = activeSnapshot.activeChampion.toLowerCase() === "jhin" && activeSnapshot.gameMode === "aram_mayhem" ? 4 : 3;
  useEffect(() => {
    setBoundSlots({});
    const { championKey, abilities } = extractChampionAbilities(activeSnapshot.activeChampion, abilityDictionary as AbilityDictionary);
    if (view === "main" && !useSimulation) void setOverlayAbilities(championKey, abilities).catch(() => {});
  }, [activeSnapshot.activeChampion, useSimulation, view]);
  const boundByAugment = useMemo(() => Object.fromEntries(Object.values(boundSlots).filter((entry) => entry.slot).map((entry) => [entry.augmentId, entry.slot])) as Record<number, AbilitySlot>, [boundSlots]);
  const augmentRecs = useMemo(
    () => offeredIds.some(Boolean)?recommendLiveV5(offeredIds, activeSnapshot, pickedAugments, modeCatalog, threats, opgg, boundByAugment):[],
    [offeredIds, activeSnapshot, pickedAugments, modeCatalog, threats, opgg, boundByAugment]
  );

  // Arka plandaki taramayı yalnızca ana pencere ayarlar.
  const scanLive = !useSimulation && Boolean(liveSnapshot?.connected) && ["arena", "aram", "aram_mayhem"].includes(activeSnapshot.gameMode);
  useEffect(() => {
    if (view === "main") void configureScanner(modeCatalog, autoScan && scanLive).catch(() => {});
  }, [view, modeCatalog, autoScan, scanLive]);

  const handleScanNow = async () => {
    setScanning(true);
    try {
      await requestScan();
    } catch (err) {
      setScanError(err instanceof Error ? err.message : String(err));
      setScanning(false);
    }
  };

  // Tarama sonucu her pencereye ayrı ayrı gelir; seçim burada yeniden yayınlanmaz.
  useEffect(() => {
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void listenScan((result) => {
      setScanning(false);
      if (simRef.current) return;
      setScanError(result.error);
      if (result.error) return;
      setLastScan(result);
      // Gizli pencerede zamanlayıcılar yavaşlar; öneri eski altın ve eşyayla hesaplanmasın.
      void pollRef.current();
      if (result.cards.length > 0) {
        setOfferedIds(result.cards.map((c) => c.matchedId ?? 0));
        setCardsOpen(true);
        setBoundSlots((prev) => reconcileBoundSlots(prev, result.cards, { cardsOpen: true }));
        return;
      }
      setCardsOpen(false);
      setBoundSlots({});
      const picked = result.pickedId;
      if (picked === null) return;
      setPickedIds((ids) => (ids.includes(picked) ? ids : [...ids, picked]));
      setOfferedIds([]);
    }).then((fn) => {
      if (disposed) fn();
      else cleanup = fn;
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void listenOverlayState(setOverlayOpen, setHudLocked).then((fn) => {
      if (disposed) fn();
      else cleanup = fn;
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, []);

  const handleSetOfferedSlot = (slotIndex: number, augmentId: number | null) => {
    const next = [...offeredIds];
    while (next.length < cardCount) next.push(0);
    next[slotIndex] = augmentId ?? 0;
    const nextBound = { ...boundSlots };
    delete nextBound[slotIndex];
    updateSelection({ offeredIds: next, boundSlots: nextBound });
  };

  const handlePickAugment = (aug: AugmentCatalogEntry) => {
    if (pickedIds.includes(aug.id)) return;
    const mine = augmentRecs.find((r) => r.augment.id === aug.id);
    if (useSimulation && mine) {
      const best = augmentRecs[0];
      logDecision({ kind: "augment", name: aug.nameTr, score: mine.score, bestName: best.augment.nameTr, bestScore: best.score });
    }
    updateSelection({ pickedIds: [...pickedIds, aug.id], offeredIds: [], boundSlots: {} });
  };

  const logDecision = (decision: Decision) => setDecisions((list) => [...list, decision]);

  const handleStartSimulation = (mode: GameMode, champion: string, rivals: string[]) => {
    setSimSnapshot(startSimulation(mode, champion, rivals));
    setDecisions([]);
    setSimMessage("");
    updateSelection({ offeredIds: [], pickedIds: [], focusIds: [], boundSlots: {} });
  };

  const handleSimulatedBuy = (item: CatalogItem | undefined) => {
    if (!item) return;
    const problem = whyNotBuy(simSnapshot, item);
    setSimMessage(problem ?? "");
    if (problem) return;
    const best = itemRecs[0];
    const score = rateItem(item, activeSnapshot, pickedAugments, threats, opgg);
    if (best) logDecision({ kind: "item", name: item.nameTr, score, bestName: best.nameTr, bestScore: best.score });
    setSimSnapshot(buyItem(simSnapshot, item));
  };

  const handleRemovePicked = (id: number) => {
    updateSelection({ pickedIds: pickedIds.filter((x) => x !== id) });
  };

  const handleToggleFocus = (riotId: string) => {
    updateSelection({
      focusIds: focusIds.includes(riotId) ? focusIds.filter((x) => x !== riotId) : [...focusIds, riotId],
    });
  };

  const handleExportItemSet = async () => {
    if (exporting) return;
    setExporting(true);
    setExportMsg(null);
    try {
      const mode = activeSnapshot.gameMode;
      const map = activeSnapshot.mapId || (mode === "classic" ? 11 : mode === "arena" ? 30 :
        mode === "aram" || mode === "aram_mayhem" ? 12 : 0);
      const msg = await exportItemSet(
        `BLZ - ${build.champ.name}${buildStyle === "auto" ? "" : ` ${build.direction}`}`,
        build.champ.id,
        [...new Set(itemRecs.map(i => i.itemId))].filter(id=>canRecommendItem(id,mode)).slice(0,6), map
      );
      setExportMsg(msg);
    } catch (err) {
      setExportMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setExporting(false);
    }
  };

  const handleToggleOverlay = async () => {
    const visible = await toggleOverlayWindow();
    setOverlayOpen(visible);
  };

  const handleSaveLlmSettings = (next: LlmSettings) => {
    setLlmSettings(next);
    try {
      localStorage.setItem("blz_llm_settings", JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const handleSaveRiotSettings = (next: RiotApiSettings) => {
    setRiotSettings(next);
    try {
      localStorage.setItem("blz_riot_settings", JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const handleToggleAutoScan = () => {
    const next = !autoScan;
    setAutoScan(next);
    try {
      localStorage.setItem("blz_auto_scan", next ? "1" : "0");
    } catch {
      // ignore
    }
  };

  const handleScoutCurrentLobby = async () => {
    setScoutLoading(true);
    setScoutError(null);
    try {
      const targets = activeSnapshot.players
        .filter((p) => p.riotId.includes("#"))
        .map((p) => ({
          riotId: p.riotId,
          championName: p.championName,
          team: p.team,
        }));
      const res = await scoutLobbyPlayers(riotSettings, targets);
      if (res.ok) {
        setScoutReports(res.players);
      } else {
        setScoutError(res.error || "Riot API lobi taraması başarısız oldu.");
      }
    } finally {
      setScoutLoading(false);
    }
  };

  const handleScoutSingleId = async (riotId: string) => {
    setScoutLoading(true);
    setScoutError(null);
    try {
      const res = await scoutLobbyPlayers(riotSettings, [
        { riotId, championName: "", team: "" },
      ]);
      if (res.ok) {
        setScoutReports(res.players);
      } else {
        setScoutError(res.error || "Oyuncu sorgusu başarısız oldu.");
      }
    } finally {
      setScoutLoading(false);
    }
  };

  // Aynı maçta gelen cevabı silme. Değişen durum için uyarı göster.
  const [askedKey, setAskedKey] = useState("");
  const coachKey = JSON.stringify([
    build.champ.id,
    build.owned.map((i) => i.id),
    offeredIds,
    pickedIds,
    focusIds,
    buildStyle,
    enemies.map((p) => p.riotId).sort(),
  ]);
  const topics = useMemo(()=>coachTopics(activeSnapshot.gameMode,modeCatalog),[activeSnapshot.gameMode,modeCatalog]);
  const coachMatch = JSON.stringify([chatEpoch,useSimulation, activeSnapshot.activeChampion, enemies.map(p=>p.riotId).sort()]);
  const coachMatchRef = useRef("");
  const reviewLog=useMemo(()=>new ReviewLog(),[chatEpoch,useSimulation,currentScenario]);
  const frame=useMemo(()=>matchFrame(activeSnapshot,pickedAugments),[activeSnapshot,pickedAugments]);
  useEffect(()=>{
    if(view!=="main"||useSimulation||!activeSnapshot.connected||activeSnapshot.staleSince||!frame.players.some(p=>p.me))return;
    const now=activeSnapshot.gameTime;
    let r=recording.current;
    const champion=activeSnapshot.activeChampion;
    if(!r||r.session.champion!==champion||now<r.last-30){
      recording.current=r={session:{id:crypto.randomUUID(),start:Date.now(),champion,mode:activeSnapshot.gameMode,stats:null},last:-1,serial:0,signature:"",written:false};
      return;
    }
    const signature=JSON.stringify([buildStyle,plan,pickedIds,offeredIds,boundByAugment,focusIds,
      frame.players.map(p=>[p.level,p.kills,p.deaths,p.assists,p.items.map(i=>[i.id,i.count])]),!!opgg]);
    if(signature===r.signature&&now-r.last<10)return;
    const meta=!r.written||(!r.session.stats&&!!opgg);
    if(opgg&&!r.session.stats)r.session.stats=opgg;
    r.last=now;r.signature=signature;
    const tick=freezeDecision(activeSnapshot,pickedAugments,offeredIds,boundByAugment,focusIds,itemRecs,augmentRecs,opgg);
    const current=r;
    void appendTick(r.session,tick,r.serial++,meta).then(()=>{current.written=true;}).catch(e=>{
      current.written=false;
      setArchiveError("Maç kaydı yazılamadı · "+String(e));
    });
  },[activeSnapshot,view,useSimulation,buildStyle,plan,pickedIds,offeredIds,boundByAugment,focusIds,frame,opgg,chatEpoch,pickedAugments,itemRecs,augmentRecs]);
  useEffect(()=>{
    if(view!=="main" || activeSnapshot.staleSince || !frame.players.length)return;
    reviewLog.observe(frame);
    const context={frame,direction:build.direction,focus:enemies.filter(p=>focusIds.includes(p.riotId)).map(p=>p.championName)};
    const items=itemRecs.map(r=>[r.itemId,r.score]);
    reviewLog.record(frame.second,"item",JSON.stringify([items,build.direction]),{...context,items:itemRecs});
    if(augmentRecs.length)reviewLog.record(frame.second,"augment",JSON.stringify([offeredIds,boundByAugment,augmentRecs.map(r=>r.score),pickedIds,build.direction]),
      {...context,offeredIds,boundByAugment,cards:augmentRecs.map(r=>({...cardChoice(r),id:r.augment.id,slot:r.resolvedSlot}))});
  },[view,frame,reviewLog,itemRecs,augmentRecs,build.direction,offeredIds,pickedIds,boundByAugment,enemies,focusIds]);
  function captureReview(kind:ReviewKind){
    const choices=kind==="item" ? alternativeItems(activeSnapshot,pickedAugments,threats,[],opgg,6).map(itemChoice)
      : [...augmentRecs].sort((a,b)=>b.score-a.score).map(cardChoice);
    return {kind,choices,second:frame.second,createdAt:new Date().toISOString(),version:"6.14.1",catalog:GAME_DATA_VERSION,plan,
      simulation:useSimulation,frame,style:buildStyle,direction:build.direction,threats,
      focus:enemies.filter(p=>focusIds.includes(p.riotId)).map(p=>p.championName),
      changes:reviewLog.changes,decisions:reviewLog.decisions,items:itemRecs,situational,
      offeredIds,boundByAugment,cards:augmentRecs,conversation,coachAdvice,provider:llmSettings.provider,model:llmSettings.model};
  }
  useEffect(() => {
    if (!activeSnapshot.activeChampion || !enemies.length || coachMatchRef.current === coachMatch) return;
    coachMatchRef.current = coachMatch;
    coachTicket.current += 1;
    setConversation([]);
    setPendingQuestion("");
    setCoachAdvice(null);
    setCoachError("");
    setLlmLoading(false);
    setAskedKey("");
  }, [coachMatch, activeSnapshot.activeChampion, enemies.length]);

  const handleAskLlm = async (question = "") => {
    question = question.trim();
    if (llmLoading || !enemies.length || !llmSettings.enabled) return;
    const ticket = ++coachTicket.current;
    setPendingQuestion(question);
    setAskedKey(coachKey);
    setLlmLoading(true);
    setCoachAdvice(null);
    setCoachError("");
    let advice: CoachAdvice | null = null;
    let error = "";
    try {
      if (question) {
        const prompt=questionPrompt(question,conversation,topics,activeSnapshot,pickedAugments,offeredIds,
          modeCatalog,threats,boundByAugment,await loadAbilities(),focusIds);
        if (ticket !== coachTicket.current) return;
        const res=await requestLlmAdvice(llmSettings,prompt);
        if (ticket !== coachTicket.current) return;
        const nextItem=itemRecs.find(rec=>findItem(rec.itemId)?.kind==="legendary");
        const answer=res.ok ? parseQuestionReply(res.advice,activeSnapshot.gameMode,nextItem?.itemId,build.owned) : "";
        if (!answer) throw new Error(res.error || "Koç yanıt vermedi. Sorunu tekrar gönderebilirsin.");
        reviewLog.record(frame.second,"question",String(ticket),{frame,question,answer,raw:res.advice,direction:build.direction,offeredIds,threats});
        setConversation(prev=>[...prev.slice(-9),{question,answer,second:frame.second}]);
        setPendingQuestion("");
        setLlmLoading(false);
        return;
      }
      const request = buildCoachRequest(
        activeSnapshot,
        pickedAugments,
        itemRecs,
        augmentRecs,
        threats,
        build,
        focusIds,
        opgg,
        await loadAbilities()
      );
      const res = await requestLlmAdvice(llmSettings, request.prompt);
      if (res.ok) {
        advice = parseCoachReply(res.advice, request);
        if (!advice) error = "Model kullanılabilir bir cevap vermedi. Tekrar sor ya da ayarlardan başka model seç.";
      } else {
        error = res.error || "LLM yanıtı alınamadı.";
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
    if (ticket !== coachTicket.current) return;
    reviewLog.record(frame.second,"coach",String(ticket),{frame,advice,direction:build.direction,offeredIds,threats});
    setCoachAdvice(advice);
    setCoachError(error);
    setLlmLoading(false);
  };

  if (view === "cards") {
    return <CardBadges cards={cardsOpen ? (lastScan?.cards ?? []) : []} recommendations={augmentRecs} />;
  }

  const handleSelectBoundSlot = (slotIndex: number, augmentId: number, slot: AbilitySlot | null) => {
    updateSelection({ boundSlots: setManualBoundSlot(boundSlots, slotIndex, augmentId, slot) });
  };

  if (view === "overlay") {
    return (
      <OverlayView
        situational={situational}
        snapshot={activeSnapshot}
        threats={threats}
        items={itemRecs}
        augments={augmentRecs}
        offeredIds={offeredIds}
        direction={build.direction}
        onNextStyle={handleNextStyle}
        pickedAugments={pickedAugments}
        onPickAugment={handlePickAugment}
        onRemovePicked={handleRemovePicked}
        cardsOpen={cardsOpen || useSimulation}
        scanError={scanError}
        scanning={scanning}
        onScanNow={handleScanNow}
        boundSlots={boundSlots}
        onSelectBoundSlot={handleSelectBoundSlot}
        locked={hudLocked}
        onToggleLock={() => void setOverlayLocked(!hudLocked)}
      />
    );
  }

  const modeBadge =
    activeSnapshot.gameMode === "arena"
      ? "ARENA"
      : activeSnapshot.gameMode === "aram_mayhem"
        ? "ARAM SAMATA"
        : activeSnapshot.rawGameMode || "GENEL";

  return (
    <div className="flex min-h-screen flex-col bg-zinc-950 text-zinc-100">
      {/* Top Bar */}
      <header className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800/90 bg-zinc-900/70 px-5 py-3">
        <div className="flex items-center gap-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-amber-500/40 bg-amber-500/15 font-mono text-xs font-black text-amber-400">
            BLZ
          </div>
          <div>
            <div className="flex items-center gap-2">
              <h1 className="text-sm font-bold tracking-tight text-zinc-100">BLZ Tactician</h1>
              <span className="rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-amber-300">
                {modeBadge}
              </span>
            </div>
            <p className="text-[11px] text-zinc-500">
              Arena & ARAM Şamata — Duruma Göre Eşya ve Eklenti Motoru ({catalogSource})
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* LCU / Live status pills */}
          <div className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-xs">
            <Radio
              className={`h-3.5 w-3.5 ${lcu?.connected ? "text-emerald-400" : "text-zinc-600"}`}
            />
            <span className="text-zinc-400">
              LCU: {lcu?.connected ? lcu.summonerName || "Bağlı" : "Kapalı"}
            </span>
          </div>

          <div className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-xs">
            <Activity
              className={`h-3.5 w-3.5 ${
                liveSnapshot?.connected ? "text-emerald-400" : "text-amber-400"
              }`}
            />
            <span className="text-zinc-400">
              {liveSnapshot?.connected
                ? liveSnapshot.staleSince ? `Bağlantı bekleniyor · son veri ${liveSnapshot.activeChampion}` : `Canlı Maç: ${liveSnapshot.activeChampion}`
                : useSimulation
                  ? "Simülasyon Aktif"
                  : "Maç Bekleniyor"}
            </span>
          </div>

          <button
            type="button"
            onClick={handleToggleOverlay}
            className={`flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
              overlayOpen
                ? "border-amber-400 bg-amber-500/15 text-amber-300"
                : "border-zinc-700 bg-zinc-800 text-zinc-200 hover:border-amber-400"
            }`}
          >
            <Layers className="h-3.5 w-3.5" />
            <span>Overlay {overlayOpen ? "Açık" : "Aç"} (F8)</span>
          </button>

          <button
            type="button"
            onClick={() => setSettingsOpen(true)}
            className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs text-zinc-200 hover:border-amber-400"
          >
            <Settings className="h-3.5 w-3.5" />
            <span>API & LLM</span>
          </button>
        </div>
      </header>

      {/* Simulation / Live Mode Banner */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/60 bg-zinc-900/40 px-5 py-2 text-xs">
        <div className="flex items-center gap-2">
          <FlaskConical className="h-3.5 w-3.5 text-amber-400" />
          <span className="font-medium text-zinc-300">Veri Kaynağı:</span>
          <button
            type="button"
            onClick={() => setUseSimulation(false)}
            className={`rounded px-2 py-0.5 ${
              !useSimulation
                ? "bg-emerald-500/20 font-semibold text-emerald-300"
                : "text-zinc-500 hover:text-zinc-300"
            }`}
          >
            Canlı Riot API
          </button>
          <button
            type="button"
            onClick={() => setUseSimulation(true)}
            className={`rounded px-2 py-0.5 ${
              useSimulation
                ? "bg-amber-500/20 font-semibold text-amber-300"
                : "text-zinc-500 hover:text-zinc-300"
            }`}
          >
            Simülasyon
          </button>
        </div>

        {useSimulation && (
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={scenarioId}
              onChange={(e) => setScenarioId(e.target.value)}
              className="rounded-md border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-200 outline-none focus:border-amber-500"
            >
              {MOCK_SCENARIOS.map((sc) => (
                <option key={sc.id} value={sc.id}>
                  {sc.label}
                </option>
              ))}
            </select>
            <span className="hidden text-[11px] text-zinc-500 lg:inline">
              {currentScenario.description}
            </span>
          </div>
        )}
      </div>

      {/* Main Content */}
      <main className="mx-auto grid w-full max-w-7xl flex-1 grid-cols-1 gap-4 p-5 lg:grid-cols-12">
        {/* Left Column: Threat analysis + Augment Engine */}
        <section className="space-y-4 lg:col-span-7">
          {useSimulation && (
            <SimulationPanel
              snapshot={simSnapshot}
              decisions={decisions}
              message={simMessage}
              onStart={handleStartSimulation}
              onAdvance={(seconds) => {
                setSimMessage("");
                setSimSnapshot(advance({ ...simSnapshot, learned:null }, seconds));
              }}
              onDeal={() => {
                const cards = dealCards(modeCatalog, pickedIds, Math.random, cardCount);
                setSimMessage(cards.length === 0 ? "Bu modda eklenti yok." : "");
                updateSelection({ offeredIds: cards });
              }}
              onBuy={handleSimulatedBuy}
              onRemoveItem={(id) => setSimSnapshot(removeItem(simSnapshot, id))}
            />
          )}

          {!useSimulation && !liveSnapshot?.connected && (
            <SpellPanel select={lcu?.champSelect ?? null} mode={lcu?.gameMode ?? "unknown"} />
          )}

          <ThreatMeter
            profile={threats}
            enemies={enemies}
            focusIds={focusIds}
            onToggleFocus={handleToggleFocus}
            onClearFocus={() => updateSelection({ focusIds: [] })}
          />

          {activeSnapshot.gameMode === "aram_mayhem" && (
            <label className="flex items-center gap-2 text-xs text-zinc-400">
              Şamata oyun yolu
              <select value={buildStyle} onChange={(event) => handleChangeStyle(event.target.value as BuildStyle)} className="rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-zinc-200">
                {styleOptions(build.native).map(o => <option key={o.id} value={o.id}>{o.label}</option>)}
              </select>
            </label>
          )}
          {augmentRecs.length>0 && <ReviewButton key={"augment"+coachMatch} kind="augment" capture={()=>captureReview("augment")}/>}
          <AugmentAdvisor
            cardCount={Math.max(cardCount, offeredIds.length)}
            boundSlots={boundSlots}
            onSelectBoundSlot={handleSelectBoundSlot}
            catalog={modeCatalog}
            offeredIds={offeredIds}
            pickedAugments={pickedAugments}
            recommendations={augmentRecs}
            scanning={scanning}
            autoScan={autoScan}
            lastScan={lastScan}
            scanError={scanError}
            onScanNow={handleScanNow}
            onToggleAutoScan={handleToggleAutoScan}
            onSetOfferedSlot={handleSetOfferedSlot}
            onPickAugment={handlePickAugment}
            onRemovePicked={handleRemovePicked}
          />

          <LobbyScout
            riotSettings={riotSettings}
            reports={scoutReports}
            loading={scoutLoading}
            error={scoutError}
            onScoutCurrentLobby={handleScoutCurrentLobby}
            onScoutSingleId={handleScoutSingleId}
            onOpenSettings={() => setSettingsOpen(true)}
          />

          <CoachPanel
            provider={llmSettings.provider}
            key={coachMatch}
            topics={topics}
            history={conversation}
            pending={pendingQuestion}
            onClear={()=>{setConversation([]);setPendingQuestion("");setCoachAdvice(null);setCoachError("");setAskedKey("");}}
            source={llmSettings.provider === "agy" ? `AGY: ${llmSettings.model}` : llmSettings.provider}
            enabled={llmSettings.enabled}
            hasMatch={enemies.length > 0}
            loading={llmLoading}
            advice={coachAdvice}
            error={coachError || (askedKey && askedKey !== coachKey ? "Durum değişti. Koç yanıtı soruyu sorduğun ana ait." : "")}
            instant={Boolean(askedKey && !coachAdvice && !pendingQuestion && !conversation.length) ? [augmentRecs.filter(r=>r.score>0&&r.score===augmentRecs[0].score).map(r=>r.augment.nameTr).join(" / "), itemRecs[0]?.nameTr].filter(Boolean).join(" · ") : ""}
            onAsk={handleAskLlm}
            onOpenSettings={() => setSettingsOpen(true)}
          />
        </section>

        {/* Right Column: Situational Item Advisor */}
        <section className="lg:col-span-5">
          {itemRecs.length>0 && <ReviewButton key={"item"+coachMatch} kind="item" capture={()=>captureReview("item")}/>}
          <ItemAdvisor
            planning={{snapshot:activeSnapshot,build,change:setPlan,options:planOptions}}
            situational={situational}
            items={itemRecs}
            build={build}
            buildStyle={buildStyle}
            onChangeStyle={handleChangeStyle}
            hasPlayers={activeSnapshot.players.length > 0}
            dataStatus={opggStatus}
            currentGold={activeSnapshot.currentGold}
            exportMessage={exportMsg}
            exporting={exporting}
            onExportToLcu={handleExportItemSet}
            onBuy={useSimulation ? (id) => handleSimulatedBuy(findItem(id)) : undefined}
          />
          <ReplayPanel error={archiveError} playing={!!liveSnapshot?.connected}/>
          <div className="mt-4">
            <TrainingPanel
              data={training.data}
              model={training.model}
              canAutoSync={view === "main" && Boolean(lcu?.connected) && !liveSnapshot?.connected}
            />
          </div>
        </section>
      </main>

      <SettingsModal
        open={settingsOpen}
        riotSettings={riotSettings}
        llmSettings={llmSettings}
        onChangeRiot={handleSaveRiotSettings}
        onChangeLlm={handleSaveLlmSettings}
        onClose={() => setSettingsOpen(false)}
      />
    </div>
  );
}
