package com.lakomics.mobile;
import android.app.Activity;
import android.os.*;
import android.content.*;
import android.graphics.Color;
import android.net.Uri;
import android.view.*;
import android.webkit.*;
import org.json.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
public final class MainActivity extends Activity {
 private static final String ORIGIN="https://app.lakomics.local";
 private static final int PAGE_BACKGROUND=Color.rgb(22,23,24);
 private PrivateVault vault;
 private android.widget.FrameLayout frame;
 private WebViewResumeCover resumeCover;
 private volatile boolean noteSnapshotSensitive;
 private boolean vaultSnapshotSensitive;
 /** UI thread only: neither owner can release the other's screen protection. */
 private void updateSecureWindow(){
  boolean secure=noteSnapshotSensitive||vaultSnapshotSensitive;
  if(secure){getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);if(resumeCover!=null)resumeCover.clear();}
  else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
  if(Build.VERSION.SDK_INT>=33)setRecentsScreenshotEnabled(!secure);
 }
 private void setVaultSnapshotSensitive(boolean value){vaultSnapshotSensitive=value;updateSecureWindow();}
 private WebView web; private SecureSettings settings; private CloudClient client; private MediaRepository media; private NotesRepository notes;
 private volatile SomiRepository somi;
 private synchronized SomiRepository somi(){if(somi==null)somi=new SomiRepository(this,client,settings,media,this::emit);return somi;}
 private final ThreadPoolExecutor workers=new ThreadPoolExecutor(6,6,30,TimeUnit.SECONDS,new ArrayBlockingQueue<>(48));
 private final ThreadPoolExecutor mediaWorkers=new ThreadPoolExecutor(4,4,30,TimeUnit.SECONDS,new ArrayBlockingQueue<>(24));
 private final ThreadPoolExecutor thumbnailWorkers=new ThreadPoolExecutor(8,8,30,TimeUnit.SECONDS,new ArrayBlockingQueue<>(48));
 // Preserve ticket submission order and batch queued visible tiles before download slots open.
 private final ThreadPoolExecutor thumbnailPrepare=new ThreadPoolExecutor(1,1,30,TimeUnit.SECONDS,new ArrayBlockingQueue<>(48));
 // Covers have their own lane: slow originals cannot occupy its six workers.
 private final ThreadPoolExecutor catalogCoverWorkers=new ThreadPoolExecutor(6,6,30,TimeUnit.SECONDS,new ArrayBlockingQueue<>(24));
 private final PerfLog.Pool perfPool=new PerfLog.Pool();
 private final ConcurrentHashMap<String,CancellationSignal> active=new ConcurrentHashMap<>();
 private final ConcurrentHashMap<String,CancellationSignal> nonEssential=new ConcurrentHashMap<>();
 private volatile boolean stopped=true;
 private boolean destroyed=false;
 /** In-app text size (Settings → 글자 크기), kept on this device: 0 follows the system font size. */
 private static final String DISPLAY_PREFERENCES="display",TEXT_ZOOM="textZoom";
 static boolean validTextZoom(int percent){return percent==0||percent==90||percent==100||percent==110||percent==125||percent==150;}
 private int savedTextZoom(){int value=getSharedPreferences(DISPLAY_PREFERENCES,MODE_PRIVATE).getInt(TEXT_ZOOM,0);return validTextZoom(value)?value:0;}
 /** The WebView's own text zoom before the in-app choice (it follows the system font size). */
 private volatile int systemTextZoom=100;
 private volatile boolean foreground=false;
 private volatile String localStatusHint="{\"configured\":false,\"endpoint\":\"\"}";
 private void refreshLocalStatusHint(){try{localStatusHint=settings.status().toString();}catch(Exception ignored){localStatusHint="{\"configured\":false,\"endpoint\":\"\"}";}}
 private static final int EXCHANGE_PICK=0x4c58,EXCHANGE_TREE=0x4c59;
 private volatile String exchangeTarget;
 private final ExchangeService.Listener exchangeListener=this::emit;
 /** Foreground-only connectivity/power changes: wake the Library pass and tell the page. */
 private final DeviceSignals deviceSignals=new DeviceSignals(this,new DeviceSignals.Listener(){
  @Override public void network(boolean online,boolean restored,boolean initial){
   AlbumReplicaService.get(MainActivity.this).networkChanged(online,restored);
   if(!initial)try{emit("lakomics-network",new JSONObject().put("online",online).put("restored",restored));}catch(JSONException ignored){}
  }
  @Override public void power(){try{emit("lakomics-power",batteryState());}catch(JSONException ignored){}}
 });
 private ExchangeService exchange(){return ExchangeService.get(this);}
 /** 보내기: the system document picker, multi-select, no storage permission. */
 private JSONObject pickForExchange(String target)throws Exception{
  if(!ExchangeTransfer.uuid(target))throw new ExchangeService.UserError("받는 기기를 선택해 주세요.");
  exchangeTarget=target;
  Intent pick=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE,true)
   .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION|Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
  runOnUiThread(()->{try{startActivityForResult(pick,EXCHANGE_PICK);}catch(ActivityNotFoundException missing){emitExchangeNotice("파일 선택기를 열 수 없습니다.");}});
  return new JSONObject().put("launched",true);
 }
 /** 폴더 보내기: the system folder picker; its transient grant covers the zipping step. */
 private JSONObject pickFolderForExchange(String target)throws Exception{
  if(!ExchangeTransfer.uuid(target))throw new ExchangeService.UserError("받는 기기를 선택해 주세요.");
  exchangeTarget=target;
  Intent pick=new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
  runOnUiThread(()->{try{startActivityForResult(pick,EXCHANGE_TREE);}catch(ActivityNotFoundException missing){emitExchangeNotice("폴더 선택기를 열 수 없습니다.");}});
  return new JSONObject().put("launched",true);
 }
 private void emitExchangeNotice(String message){try{emit("lakomics-exchange-notice",new JSONObject().put("message",message));}catch(JSONException ignored){}}
 /** 열기: hand the saved Downloads entry to a viewer app with a read grant. */
 private void openExchange(String id)throws Exception{
  Uri uri=exchange().savedUri(id);String type=getContentResolver().getType(uri);
  Intent view=new Intent(Intent.ACTION_VIEW).setDataAndType(uri,type==null?"application/octet-stream":type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
  FutureTask<Void> start=new FutureTask<>(()->{startActivity(view);return null;});
  runOnUiThread(start);
  try{start.get(5,TimeUnit.SECONDS);}
  catch(java.util.concurrent.ExecutionException e){if(e.getCause() instanceof ActivityNotFoundException)throw new ExchangeService.UserError("이 파일을 열 수 있는 앱이 없습니다.");throw new IOException("Cannot open");}
 }
 /** Opens the share sheet unless the viewer that asked has already gone (its request was cancelled). */
 private void startChooser(Intent chooser,CancellationSignal signal)throws Exception{
  FutureTask<Void> start=new FutureTask<>(()->{signal.throwIfCanceled();startActivity(chooser);return null;});
  runOnUiThread(start);
  try{start.get(5,TimeUnit.SECONDS);}
  catch(java.util.concurrent.ExecutionException e){if(e.getCause() instanceof OperationCanceledException)throw (OperationCanceledException)e.getCause();if(e.getCause() instanceof ActivityNotFoundException)throw new ExchangeService.UserError("공유할 수 있는 앱이 없습니다.");throw new IOException("Cannot share");}
 }
 // Metering follows the WebView warm-up policy; native also fences queued work on pause.
 private boolean ticketWarmAllowed(){return foreground&&batteryAllowsWarm();}
 private JSONObject batteryState()throws JSONException{
  Intent battery=registerReceiver(null,new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
  int raw=battery==null?-1:battery.getIntExtra(BatteryManager.EXTRA_LEVEL,-1);
  int scale=battery==null?-1:battery.getIntExtra(BatteryManager.EXTRA_SCALE,-1);
  int level=raw>=0&&scale>0?(int)(100L*raw/scale):-1;
  int state=battery==null?-1:battery.getIntExtra(BatteryManager.EXTRA_STATUS,-1);
  boolean charging=state==BatteryManager.BATTERY_STATUS_CHARGING||state==BatteryManager.BATTERY_STATUS_FULL;
  PowerManager power=(PowerManager)getSystemService(Context.POWER_SERVICE);
  return new JSONObject().put("charging",charging).put("level",level).put("powerSave",power==null||power.isPowerSaveMode());
 }
 private boolean batteryAllowsWarm(){try{JSONObject b=batteryState();return b.optBoolean("charging")||(b.optInt("level",-1)>=50&&!b.optBoolean("powerSave",true));}catch(Exception e){return false;}}
 private JSONObject connectionStatus()throws Exception{return settings.status().put("battery",batteryState());}
 private static JSONObject mediaBusy(){try{return new JSONObject().put("code","media_busy");}catch(JSONException e){return null;}}
 private static boolean optionalWork(String op){return Arrays.asList("thumbnail","media","collectionArtwork","homeCover","catalogImage","somiImage","providerImage","mediaTickets","pickerRefresh").contains(op);}
 private void cancelOptional(String id,CancellationSignal signal){
  signal.cancel();nonEssential.remove(id,signal);
  try{emit("lakomics-native",new JSONObject().put("id",id).put("ok",false).put("cancelled",true));}catch(JSONException ignored){}
 }
 private void stopNonEssential(){stopped=true;for(Map.Entry<String,CancellationSignal> entry:nonEssential.entrySet())cancelOptional(entry.getKey(),entry.getValue());}
 @Override public void onCreate(Bundle b){StartupPerf.begin();long step=StartupPerf.clock();super.onCreate(b);restoreRoute=b!=null;settings=new SecureSettings(this);refreshLocalStatusHint();client=new CloudClient(settings);StartupPerf.step("settings",step);
  step=StartupPerf.clock();notes=new NotesRepository(this,settings);StartupPerf.step("notesDb",step);
  step=StartupPerf.clock();vault=new PrivateVault(this,state->emit("lakomics-vault",state),this::setVaultSnapshotSensitive);StartupPerf.step("vaultInit",step);
  step=StartupPerf.clock();
  try{media=MediaRepository.get(this);}catch(IllegalStateException ignored){}StartupPerf.step("mediaCacheInit",step);
  configureWindow();
  frame=new android.widget.FrameLayout(this);frame.setBackgroundColor(PAGE_BACKGROUND);setContentView(frame);
  // The host alone handles keyboard resize; system bars stay transient overlays.
  if(Build.VERSION.SDK_INT>=30)frame.setOnApplyWindowInsetsListener((v,insets)->{v.setPadding(0,0,0,insets.getInsets(WindowInsets.Type.ime()).bottom);return new WindowInsets.Builder(insets).setInsets(WindowInsets.Type.ime(),android.graphics.Insets.NONE).build();});
  createWebView();
  resumeCover=new WebViewResumeCover(frame,()->!noteSnapshotSensitive&&(getWindow().getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)==0);
  step=StartupPerf.clock();ExchangeService.get(this).addListener(exchangeListener);StartupPerf.step("exchangeInit",step);
  hideStatusBar();StartupPerf.phase("onCreateEnd");
 }
 // True when the system recreated this activity (or the renderer died): the page then reopens the tab the user was on instead of Home.
 private boolean restoreRoute;
 private static final String INDEX_URL=ORIGIN+"/index.html";
 private void createWebView(){
  long step=StartupPerf.clock();web=new WebView(this);StartupPerf.step("webViewInit",step);StartupPerf.phase("webViewCreated");web.setBackgroundColor(PAGE_BACKGROUND);
  frame.addView(web,0,new android.widget.FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT,ViewGroup.LayoutParams.MATCH_PARENT));
  // Status bars are transient overlays: never turn their visibility into page padding.
  // Keep navigation/cutout insets for CSS env(safe-area-inset-*), and the frame's IME handling.
  web.setOnApplyWindowInsetsListener((v,insets)->{
   if(Build.VERSION.SDK_INT>=30)return new WindowInsets.Builder(insets).setInsets(WindowInsets.Type.statusBars(),android.graphics.Insets.NONE).setInsetsIgnoringVisibility(WindowInsets.Type.statusBars(),android.graphics.Insets.NONE).build();
   return insets.replaceSystemWindowInsets(insets.getSystemWindowInsetLeft(),0,insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());
  });
  WebSettings s=web.getSettings();
  // Applied before the page loads, so the first paint already has the chosen text size.
  // Tiny printed text (manga spines) must keep its size; app UI text never goes below 13px.
  s.setMinimumFontSize(1);s.setMinimumLogicalFontSize(1);
  systemTextZoom=s.getTextZoom();int textZoom=savedTextZoom();if(textZoom>0)s.setTextZoom(textZoom);
  s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);s.setSupportZoom(false);s.setBuiltInZoomControls(false);s.setDisplayZoomControls(false);s.setAllowFileAccess(false);s.setAllowContentAccess(false);s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);s.setMediaPlaybackRequiresUserGesture(false);s.setJavaScriptCanOpenWindowsAutomatically(false);s.setSupportMultipleWindows(false);s.setSaveFormData(false);s.setSafeBrowsingEnabled(true);
  CookieManager.getInstance().setAcceptCookie(false);WebView.setWebContentsDebuggingEnabled(PerfLog.enabled());
  web.addJavascriptInterface(new Bridge(),"LakomicsNative");
  web.setWebViewClient(new WebViewClient(){
   @Override public void onPageStarted(WebView v,String url,android.graphics.Bitmap icon){if(url!=null&&url.startsWith(INDEX_URL))StartupPerf.phase("pageStarted");}
   @Override public void onPageFinished(WebView v,String url){if(url!=null&&url.startsWith(INDEX_URL))StartupPerf.phase("pageFinished");}
   @Override public boolean shouldOverrideUrlLoading(WebView view,WebResourceRequest r){return !bundled(r.getUrl());}
   @Override public WebResourceResponse shouldInterceptRequest(WebView view,WebResourceRequest r){Uri u=r.getUrl();if(bundled(u)){if(u.getPath()!=null && u.getPath().startsWith("/vault/"))return vault.serve(r);if(u.getPath()!=null && u.getPath().startsWith(MediaStreamProxy.PREFIX))return mediaStream(r);return asset(u);}if(r.isForMainFrame() || !"https".equals(u.getScheme()))return denied();return null;}
   @Override public void onReceivedSslError(WebView v,android.webkit.SslErrorHandler h,android.net.http.SslError e){h.cancel();}
   @Override public boolean onRenderProcessGone(WebView v,RenderProcessGoneDetail d){
    if(resumeCover!=null)resumeCover.clear();
    // A dead renderer cannot be resumed or reused. Reload the bundled app; React state
    // is gone, while durable drafts/settings remain in their existing repositories.
    if(web==v)web=null;
    frame.removeView(v);v.destroy();
    // Lock events must not evaluate JavaScript on the dead instance.
    vault.setVisible(false);notes.lockSecrets();stopRequests();noteSnapshotSensitive=false;
    updateSecureWindow();
    restoreRoute=true;
    if(!destroyed&&foreground)createWebView();
    return true;
   }
  });StartupPerf.phase("loadUrl");web.loadUrl(restoreRoute?INDEX_URL+"?restore=1":INDEX_URL);restoreRoute=false;
 }
 // The bundled FAULT game (single self-contained file: inline scripts, data: font) runs only as a same-origin
 // frame of the app. It gets no network access beyond this origin and blob: photos handed over by the app.
 private static final String FAULT_GAME_CSP="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' blob:; font-src data:; media-src blob:; connect-src 'self' blob:; frame-src 'none'; frame-ancestors 'self'; object-src 'none'; base-uri 'none'; form-action 'none'";
 static boolean faultGame(String path){return path!=null && path.matches("/assets/fault-[A-Za-z0-9_-]+\\.html");}
 private static boolean bundled(Uri u){return "https".equals(u.getScheme()) && "app.lakomics.local".equals(u.getHost()) && u.getPort()==-1 && u.getUserInfo()==null;}
 /** Library media through the native Range proxy; blocks this WebView thread until storage answers. */
 private WebResourceResponse mediaStream(WebResourceRequest r){
  Uri u=r.getUrl();String path=u.getPath();
  if(media==null || r.isForMainFrame() || u.getQuery()!=null || u.getFragment()!=null || path==null || !path.matches("/media-stream/[0-9a-f]{32}"))return denied();
  String range=null;for(Map.Entry<String,String> e:r.getRequestHeaders().entrySet())if(e.getKey().equalsIgnoreCase("Range"))range=e.getValue();
  MediaStreamProxy.Response response;
  try{response=media.stream(path.substring(MediaStreamProxy.PREFIX.length()),r.getMethod(),range);}catch(RuntimeException e){return denied();}
  try{return new WebResourceResponse(response.mime,null,response.status,response.reason,response.headers,response.body);}
  catch(RuntimeException e){try{response.body.close();}catch(IOException ignored){}return denied();}
 }
 private WebResourceResponse denied(){return new WebResourceResponse("text/plain","UTF-8",403,"Forbidden",Collections.emptyMap(),new ByteArrayInputStream(new byte[0]));}
 private WebResourceResponse asset(Uri u){try{String p=u.getPath();if(p==null || p.contains("..") || p.contains("\\"))return denied();if(p.startsWith("/media-cache/") || p.startsWith("/thumbnail-cache/")){String[] parts=p.split("/");if(parts.length!=4 || media==null)return denied();String type=u.getQueryParameter("mime");if(!MediaRepository.imageMime(type))type="image/webp";Map<String,String> cacheHeaders=new HashMap<>();cacheHeaders.put("Cache-Control","private, max-age="+ThumbnailCache.MAX_AGE_SECONDS+", immutable");cacheHeaders.put("X-Content-Type-Options","nosniff");return new WebResourceResponse(type,null,200,"OK",cacheHeaders,media.stream(parts[3],Long.parseLong(parts[2])));}if(p.equals("/"))p="/index.html";String mime=p.endsWith(".html")?"text/html":p.endsWith(".js")?"text/javascript":p.endsWith(".css")?"text/css":p.endsWith(".woff2")?"font/woff2":p.endsWith(".ttf")?"font/ttf":p.endsWith(".svg")?"image/svg+xml":"application/octet-stream";
  Map<String,String> headers=new HashMap<>();headers.put("Cache-Control",p.matches("/assets/(?:[^/]+/)*[^/]+-[A-Za-z0-9_-]{8}\\.[^/.]+")?"max-age=31536000, immutable":"no-store");headers.put("X-Content-Type-Options","nosniff");headers.put("Content-Security-Policy",faultGame(p)?FAULT_GAME_CSP:"default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' https: data: blob:; media-src https: blob:; font-src 'self'; connect-src https:; frame-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'");return new WebResourceResponse(mime,"UTF-8",200,"OK",headers,getAssets().open(p.substring(1)));}catch(Exception e){return denied();}}
 private void emit(String event,JSONObject detail){runOnUiThread(()->{if(!destroyed && web!=null && web.getUrl()!=null && web.getUrl().startsWith(ORIGIN+"/"))web.evaluateJavascript("window.dispatchEvent(new CustomEvent("+JSONObject.quote(event)+",{detail:"+(detail==null?"null":detail.toString())+"}))",null);});}
 private void reply(String id,boolean ok,Object data,String error){reply(id,ok,data,error,null,null);}
 private void reply(String id,boolean ok,Object data,String error,Integer status,Object details){try{emit("lakomics-native",new JSONObject().put("id",id).put("ok",ok).put("status",status==null?JSONObject.NULL:status).put("data",data==null?JSONObject.NULL:data).put("error",error==null?JSONObject.NULL:error).put("details",details==null?JSONObject.NULL:details));}catch(JSONException ignored){}}
 private void cancelOtherRequests(CancellationSignal current){for(CancellationSignal s:active.values())if(s!=current)s.cancel();}
 /** A durable outbox send for another connection than the configured one; nothing was sent. */
 static final class ConnectionChanged extends IOException{ConnectionChanged(){super("Connection changed");}}
 /**
  * The stored connection for one API call. A WebView outbox names the endpoint its intent
  * was queued on (`connection`); the call is refused unless that is still the configured
  * endpoint, and it then goes to exactly the connection that was checked.
  */
 private JSONObject connectionFor(JSONObject p)throws Exception{
  JSONObject connection=settings.read();
  if(p.has("connection")&&!p.getString("connection").equals(connection.optString("endpoint","")))throw new ConnectionChanged();
  return connection;
 }
 private static String errorMessage(Exception e){
  if(e instanceof IOException && Arrays.asList("SOMI_LOGIN_REQUIRED","SOMI_POST_GONE","SOMI_NO_IMAGES").contains(e.getMessage()))return e.getMessage();
  if(e instanceof ConnectionChanged)return "서버 연결이 바뀌어 전송을 미뤘습니다.";
  if(e instanceof VaultCrypto.Invalid || e instanceof ExchangeService.UserError || e instanceof NotesRepository.UserError)return e.getMessage();
  if(e instanceof CloudClient.HttpFailure){int status=((CloudClient.HttpFailure)e).status;if(status==401 || status==403)return "인증에 실패했습니다. 토큰을 확인해 주세요.";if(status==404)return "요청한 정보를 찾을 수 없습니다.";return "서버가 요청을 처리하지 못했습니다. 잠시 후 다시 시도해 주세요.";}
  if(e instanceof java.net.SocketTimeoutException)return "연결 시간이 초과되었습니다. 다시 시도해 주세요.";
  if(e instanceof java.net.UnknownHostException || e instanceof java.net.ConnectException)return "서버에 연결할 수 없습니다. 주소와 네트워크를 확인해 주세요.";
  if(e instanceof javax.net.ssl.SSLException)return "서버의 보안 연결을 확인할 수 없습니다.";
  if(e instanceof UnsupportedOperationException)return "지원하지 않는 요청입니다.";
  if(e instanceof IllegalArgumentException || e instanceof java.net.URISyntaxException)return "서버 주소, 토큰 또는 요청 형식을 확인해 주세요.";
  if(e instanceof IllegalStateException)return "먼저 서버 연결을 설정해 주세요.";
  return "요청에 실패했습니다. 연결 상태를 확인하고 다시 시도해 주세요.";
 }
 private void stopRequests(){for(CancellationSignal s:active.values())s.cancel();active.clear();}
 private JSONObject cacheStatus()throws Exception{if(media==null)throw new IOException("Cache unavailable");return media.status();}
 private JSONObject pickerStatus()throws Exception{
  JSONObject status=PickerLibrary.get(this).status().put("supported",Build.VERSION.SDK_INT>=33);
  if(Build.VERSION.SDK_INT>=33)try{status.put("eligible",android.provider.MediaStore.isSupportedCloudMediaProviderAuthority(getContentResolver(),PickerLibrary.AUTHORITY));status.put("selected",android.provider.MediaStore.isCurrentCloudMediaProviderAuthority(getContentResolver(),PickerLibrary.AUTHORITY));}catch(RuntimeException ignored){}
  return status;
 }
 /** Album replica status for the native/WebView bridge. */
 private JSONObject albumStatus()throws Exception{return AlbumReplicaService.get(this).status();}
 /**
  * Copy a bounded metadata string the user explicitly asked for.
  *
  * Runs on the UI thread and waits for it, so the reply reports the clipboard write
  * itself: posting and then answering immediately would claim success before the write
  * happened, or after it silently failed.
  */
 private void copyText(final String text,final CancellationSignal signal)throws Exception{
  final String value=ClipboardPolicy.text(text),label=ClipboardPolicy.label();
  final FutureTask<Void> write=new FutureTask<>(()->{signal.throwIfCanceled();ClipboardManager manager=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);if(manager==null)throw new IOException("Clipboard unavailable");manager.setPrimaryClip(ClipData.newPlainText(label,value));return null;});
  runOnUiThread(write);
  try{write.get(5,TimeUnit.SECONDS);}
  catch(java.util.concurrent.ExecutionException e){Throwable cause=e.getCause();if(cause instanceof Exception)throw (Exception)cause;throw new IOException("Clipboard write failed");}
  finally{write.cancel(false);}
 }
 private JSONObject thumbnail(String id,String revision,CancellationSignal signal)throws Exception{return media==null?client.api("/v1/library/assets/"+Uri.encode(id)+"/media-ticket","POST",new JSONObject().put("variant","thumbnail"),signal):media.browser(id,"thumbnail","image/webp",revision,signal);}
 /** Fingerprint (BiometricPrompt, API 28+) can open secret notes; the PIN is always the fallback. */
 private boolean biometricAvailable(){
  if(Build.VERSION.SDK_INT<28)return false;
  if(Build.VERSION.SDK_INT>=30){android.hardware.biometrics.BiometricManager m=getSystemService(android.hardware.biometrics.BiometricManager.class);return m!=null&&m.canAuthenticate(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG)==android.hardware.biometrics.BiometricManager.BIOMETRIC_SUCCESS;}
  if(Build.VERSION.SDK_INT>=29){android.hardware.biometrics.BiometricManager m=getSystemService(android.hardware.biometrics.BiometricManager.class);return m!=null&&m.canAuthenticate()==android.hardware.biometrics.BiometricManager.BIOMETRIC_SUCCESS;}
  return getPackageManager().hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT);
 }
 /** Shows the system fingerprint prompt and waits for its result on this worker thread. */
 private void authenticateBiometric(CancellationSignal signal)throws Exception{
  if(Build.VERSION.SDK_INT<28||!biometricAvailable())throw new NotesRepository.UserError("이 기기에서는 지문으로 열 수 없습니다. PIN을 입력해 주세요.");
  final CountDownLatch done=new CountDownLatch(1);final String[] failure={null};final CancellationSignal prompt=new CancellationSignal();
  signal.setOnCancelListener(prompt::cancel);
  runOnUiThread(()->{
   try{
    Executor main=getMainExecutor();
    android.hardware.biometrics.BiometricPrompt.Builder builder=new android.hardware.biometrics.BiometricPrompt.Builder(this).setTitle("암호 메모 열기").setSubtitle("지문으로 이 기기의 암호 메모를 엽니다")
     .setNegativeButton("PIN 입력",main,(dialog,which)->{failure[0]="";done.countDown();});
    if(Build.VERSION.SDK_INT>=29)builder.setConfirmationRequired(false);
    if(Build.VERSION.SDK_INT>=30)builder.setAllowedAuthenticators(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG);
    builder.build().authenticate(prompt,main,new android.hardware.biometrics.BiometricPrompt.AuthenticationCallback(){
     @Override public void onAuthenticationSucceeded(android.hardware.biometrics.BiometricPrompt.AuthenticationResult result){done.countDown();}
     @Override public void onAuthenticationError(int code,CharSequence message){
      failure[0]=code==android.hardware.biometrics.BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED||code==android.hardware.biometrics.BiometricPrompt.BIOMETRIC_ERROR_CANCELED?"":"지문으로 열지 못했습니다. PIN을 입력해 주세요.";done.countDown();}
    });
   }catch(RuntimeException e){failure[0]="지문 인증을 시작하지 못했습니다. PIN을 입력해 주세요.";done.countDown();}
  });
  // The WebView request times out at 45 s; close the prompt before that.
  if(!done.await(40,TimeUnit.SECONDS)){prompt.cancel();throw new NotesRepository.UserError("지문 인증 시간이 지났습니다. 다시 시도하거나 PIN을 입력해 주세요.");}
  signal.throwIfCanceled();
  if(failure[0]!=null)throw new NotesRepository.UserError(failure[0].isEmpty()?"PIN을 입력해 주세요.":failure[0]);
 }
 private final Handler clipboardHandler=new Handler(Looper.getMainLooper());
 /** The clip this app placed for a secret value (its timestamp), until it is cleared or replaced. */
 private long secretClip=-1,secretClipDue=0;
 private boolean watchingClips;
 /** While Lakomics has focus: a newer clip (copied here or in the WebView) is not cleared later. */
 private final ClipboardManager.OnPrimaryClipChangedListener secretClipReplaced=()->{
  if(secretClip<0)return;
  ClipboardManager manager=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);if(manager==null)return;
  ClipDescription now;try{now=manager.getPrimaryClipDescription();}catch(RuntimeException e){now=null;}
  if(now!=null&&now.getTimestamp()!=secretClip){secretClip=-1;clipboardHandler.removeCallbacks(this.clearSecretClip);SecretClipReceiver.cancel(this);}
 };
 /**
  * Copies a secret-note value, marked sensitive so the system hides its preview, and clears
  * it after 30 s if the clipboard still holds it, also while Lakomics is in the background
  * (SecretClipReceiver). The value is never logged.
  */
 private void copySecret(final String text,final CancellationSignal signal)throws Exception{
  final String value=ClipboardPolicy.text(text);
  final FutureTask<Void> write=new FutureTask<>(()->{signal.throwIfCanceled();ClipboardManager manager=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);if(manager==null)throw new IOException("Clipboard unavailable");
   ClipData clip=ClipData.newPlainText(ClipboardPolicy.label(),value);PersistableBundle extras=new PersistableBundle();
   extras.putBoolean(Build.VERSION.SDK_INT>=33?ClipDescription.EXTRA_IS_SENSITIVE:"android.content.extra.IS_SENSITIVE",true);clip.getDescription().setExtras(extras);
   manager.setPrimaryClip(clip);ClipDescription placed=manager.getPrimaryClipDescription();
   secretClip=placed==null?-1:placed.getTimestamp();secretClipDue=SystemClock.uptimeMillis()+30_000;
   if(!watchingClips){manager.addPrimaryClipChangedListener(secretClipReplaced);watchingClips=true;}
   if(secretClip>=0)SecretClipReceiver.schedule(this,secretClip,SystemClock.elapsedRealtime()+30_000);else SecretClipReceiver.cancel(this);
   clipboardHandler.removeCallbacks(clearSecretClip);clipboardHandler.postDelayed(clearSecretClip,30_000);return null;});
  runOnUiThread(write);
  try{write.get(5,TimeUnit.SECONDS);}
  catch(java.util.concurrent.ExecutionException e){Throwable cause=e.getCause();if(cause instanceof Exception)throw (Exception)cause;throw new IOException("Clipboard write failed");}
  finally{write.cancel(false);}
 }
 /** Runs on the main thread when due; a frozen background process is covered by the alarm, and focus retries. */
 private final Runnable clearSecretClip=()->{
  if(secretClip<0||SystemClock.uptimeMillis()<secretClipDue)return;
  SecretClipReceiver.clearIfOurs(this,secretClip);
  secretClip=-1;SecretClipReceiver.cancel(this);
 };
 final class Bridge {
  /** Set synchronously before React paints a secret screen; no snapshot of its contents. */
  @JavascriptInterface public void setResumeSnapshotSensitive(boolean value){
   noteSnapshotSensitive=value;
   runOnUiThread(()->updateSecureWindow());
  }
  @JavascriptInterface public void cancel(String id){CancellationSignal s=active.remove(id);if(s!=null)s.cancel();}
  /** Local startup hint only: never exposes the saved token or performs a network check. */
  @JavascriptInterface public String localStatus(){return localStatusHint;}
  @JavascriptInterface public boolean perfEnabled(){return PerfLog.enabled();}
  /** Settings → 글자 크기: read synchronously so the row shows the saved choice at once. */
  @JavascriptInterface public int textZoom(){return savedTextZoom();}
  /** Saves the choice on this device and applies it to the live WebView; refuses unknown values. */
  @JavascriptInterface public boolean setTextZoom(int percent){
   if(!validTextZoom(percent))return false;
   getSharedPreferences(DISPLAY_PREFERENCES,MODE_PRIVATE).edit().putInt(TEXT_ZOOM,percent).apply();
   runOnUiThread(()->{if(!destroyed&&web!=null)web.getSettings().setTextZoom(percent>0?percent:systemTextZoom);});
   return true;
  }
  @JavascriptInterface public void request(String id,String operation,String payload){
   if("perfLog".equals(operation)){
    if(PerfLog.enabled())try{workers.execute(()->PerfLog.javascript(payload));}catch(RejectedExecutionException ignored){/* Best-effort instrumentation. */}
    return;
   }
   // A note save carries up to 128 KiB of text (256 KiB plaintext); every other request stays small.
   if(id==null || id.length()>128 || payload==null || payload.length()>(operation!=null&&operation.startsWith("notes")?1_048_576:65536)){return;}CancellationSignal signal=new CancellationSignal();if(active.putIfAbsent(id,signal)!=null)return;
   if("vaultShow".equals(operation)){
    try{final boolean visible=new JSONObject(payload).getBoolean("visible");runOnUiThread(()->{
     if(destroyed){active.remove(id);return;}
     vault.setVisible(visible);web.setImportantForAutofill(visible?View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS:View.IMPORTANT_FOR_AUTOFILL_AUTO);
     try{workers.execute(()->{try{if(!signal.isCanceled())reply(id,true,visible?vault.inspect():vault.state(),null);}catch(Exception e){reply(id,false,null,errorMessage(e));}finally{active.remove(id,signal);}});}
     catch(RejectedExecutionException e){active.remove(id,signal);reply(id,false,null,"잠시 후 다시 시도해 주세요.");}
    });}catch(JSONException e){active.remove(id,signal);reply(id,false,null,"보관함 화면을 열 수 없습니다.");}return;
   }
   if("vaultUnlock".equals(operation))signal.setOnCancelListener(()->vault.lock("보관함 열기가 취소되었습니다"));
   if("vaultLock".equals(operation)){vault.lock("보관함이 잠겼습니다");try{reply(id,true,vault.state(),null);}catch(JSONException ignored){}active.remove(id);return;}
   final long vaultEpoch="vaultUnlock".equals(operation)?vault.epoch():0;
   // Insert before reading the pause fence: stop sees the entry or this caller cancels it.
   if(optionalWork(operation)){nonEssential.put(id,signal);if(stopped)cancelOptional(id,signal);}
   boolean cover=false;
   if("catalogImage".equals(operation)||"somiImage".equals(operation))try{cover="cover".equals(new JSONObject(payload).optString("kind"));}catch(JSONException ignored){}
   final boolean catalogCover=cover;
   boolean small=operation.equals("thumbnail")||operation.equals("homeCover")||operation.equals("providerImage");
   if(operation.equals("collectionArtwork"))try{String variant=new JSONObject(payload).optString("variant");small="thumbnail".equals(variant)||"medium".equals(variant);}catch(JSONException ignored){}
   // Small images use the separate eight-worker thumbnail lane; originals keep four workers.
   final ThreadPoolExecutor mediaLane=catalogCover?catalogCoverWorkers:small?thumbnailWorkers:mediaWorkers;
   final PerfLog.Op perf=PerfLog.enabled()&&(operation.equals("thumbnail")||operation.equals("media")||catalogCover||operation.equals("collectionArtwork"))?perfPool.submit(catalogCover?"catalogCover":operation,mediaLane.getQueue().size()):null;
   final boolean mediaWork=operation.equals("thumbnail") || operation.equals("media") || operation.equals("collectionArtwork") || operation.equals("homeCover") || operation.equals("catalogImage") || operation.equals("somiImage") || operation.equals("providerImage");
   final MediaRepository.PreparedThumbnail[] prepared={null};
   final StartupPerf.Request startup=StartupPerf.submit(operation,payload,mediaWork?mediaLane:workers,mediaWork?(catalogCover?"catalogCover":small?"thumbnail":"media"):"bridge");
   final Runnable task=()->{if(startup!=null)startup.start();if(perf!=null)perfPool.start(perf);try{signal.throwIfCanceled();JSONObject p=new JSONObject(payload);Object data;
    if(perf!=null){perf.asset=PerfLog.id(p.optString(catalogCover?"workId":operation.equals("collectionArtwork")?"artworkId":"assetId",p.optString("id")));perf.request=PerfLog.id(p.optString("perfId"));if(catalogCover)perf.jsQueue=PerfLog.millis(p,"jsQueueMs");}
    switch(operation){
     case "somiStatus":data=somi().status(p.optBoolean("collect"));break;
     case "somiLogin":data=somi().login();break;
     case "somiLogout":data=somi().logout();break;
     case "somiSearch":data=somi().search(p);break;
     case "somiRefresh":data=somi().refresh(p.optBoolean("full"));break;
     case "somiFillCovers":data=somi().fill(p.getJSONArray("ids"),signal);break;
     case "somiOpen":data=somi().open(p.getString("id"));break;
     case "somiImage":data="cover".equals(p.optString("kind"))?somi().cover(p.getString("id"),p.optBoolean("refresh"),signal):somi().image(p.getString("id"),p.getInt("index"),signal);break;
     case "somiBookmark":data=somi().toggle(p.getString("id"));break;
     case "somiPage":data=somi().savePage(p.getString("id"),p.getInt("page"));break;
     case "somiFlush":somi().flush();data=new JSONObject();break;
     case "vaultPick":data=vault.pick();break;
     case "vaultState":data=vault.inspect();break;
     case "vaultUnlock":data=vault.unlock(p.getString("secret"),p.optBoolean("recovery"),signal,vaultEpoch);break;
     case "notesState":data=notes.state();break;
     case "notesUnlock":data=notes.unlock(p.getString("key"));break;
     case "notesSave":data=notes.save(payload);break;
     case "notesSync":data=notes.sync(signal);break;
     case "notesDismissConflictCopy":data=notes.dismissConflictCopy(p.getString("id"));break;
     case "notesLedgerMonthId":data=notes.ledgerMonthId(p.getString("ledger"),p.getString("month"));break;
     // Secret notes (암호 메모): a per-device PIN or the fingerprint opens an in-process session.
     case "notesSecretStatus":data=notes.secretStatus().put("biometric",biometricAvailable());break;
     case "notesSecretSetPin":data=notes.secretSetPin(p.optString("pin"));break;
     case "notesSecretUnlock":if(p.optBoolean("biometric")){long generation=notes.secretUnlockGeneration();authenticateBiometric(signal);data=notes.secretUnlockBiometric(generation);}else data=notes.secretUnlock(p.optString("pin"));break;
     case "notesSecretResetPin":data=notes.secretResetPin(p.optString("recoveryKey"),p.optString("pin"));break;
     case "notesSecretLock":notes.lockSecrets();data=new JSONObject();break;
     case "notesSecretTouch":data=notes.touchSecrets();break;
     case "notesRecoveryKey":data=notes.recoveryKey();break;
     case "notesCopySecret":copySecret(p.getString("text"),signal);data=new JSONObject();break;
     case "status":data=connectionStatus();break;
     case "cacheStatus":data=cacheStatus();break;
     case "clearCache":if(media==null)throw new IOException();media.clear();data=cacheStatus();break;
     case "thumbnail":data=prepared[0]==null?thumbnail(p.getString("assetId"),p.optString("revision",""),signal):media.browser(p.getString("assetId"),"thumbnail","image/webp",p.optString("revision",""),signal,prepared[0]);break;
     case "thumbnailsCached":if(media==null)throw new IOException("Cache unavailable");data=media.thumbnailsCached(p.getJSONArray("assetIds"),p.optJSONArray("revisions"),signal);break;
     case "collectionArtworksCached":if(media==null)throw new IOException("Cache unavailable");data=media.collectionArtworksCached(p.getJSONArray("items"),signal);break;
     case "collectionArtwork":if(media==null)throw new IOException("Cache unavailable");data=media.collectionArtwork(p.getString("collectionId"),p.getString("artworkId"),p.getString("variant"),p.getString("revision"),p.optString("digest",""),signal);break;
     case "homeCover":data=media==null?client.api("/v1/home/covers/"+p.getString("sha256")+"/media-ticket","POST",new JSONObject(),signal):media.homeCover(p.getString("sha256"),signal);break;
     case "providerImage":data=client.providerImageFor(connectionFor(p),p.getString("path"),signal);break;
     case "catalogImage":if(media==null)throw new IOException("Cache unavailable");data=media.catalogImage(p.getString("workId"),p.getString("revision"),p.getString("kind"),p.getInt("index"),p.getString("url"),signal);break;
     case "mediaTickets":data=media==null?new JSONObject().put("items",new JSONArray()):!ticketWarmAllowed()?new JSONObject().put("items",new JSONArray()).put("waiting","power"):media.prewarmTickets(p.getJSONArray("assetIds"),signal,MainActivity.this::ticketWarmAllowed);break;
     case "media":data=media==null?client.api("/v1/library/assets/"+Uri.encode(p.getString("assetId"))+"/media-ticket","POST",new JSONObject().put("variant","original"),signal):media.browser(p.getString("assetId"),"original",p.optString("mime"),signal);break;
     case "pickerStatus":data=pickerStatus();break;
     case "albumStatus":data=albumStatus();break;
     case "syncSignals":data=AlbumReplicaService.get(MainActivity.this).syncSignals();break;
     case "albumTree":data=albumStatus().put("albums",AlbumReplicaService.get(MainActivity.this).albumList());break;
     case "albumMemberships":data=AlbumReplicaService.get(MainActivity.this).membershipState(p.getString("assetId"));break;
     case "albumMembershipSet":data=AlbumReplicaService.get(MainActivity.this).setMembership(p.getString("assetId"),p.getString("albumId"),p.getBoolean("desiredState"));break;
     case "albumMembershipSetMany":data=AlbumReplicaService.get(MainActivity.this).setMembershipMany(p.getString("albumId"),p.getJSONArray("assetIds"),p.getBoolean("desiredState"));break;
     case "albumMembershipResolve":data=AlbumReplicaService.get(MainActivity.this).resolveMembership(p.getString("assetId"),p.getString("albumId"),p.getString("action"));break;
     // The single-Asset Classification editor. Both operations are narrow: the read
     // returns the visible assignment plus the live hierarchy, and the write accepts only
     // an Asset id and a desired Classification id (null for unassigned). The native layer
     // owns every protocol field — operation id, library, epoch, contract, command name and
     // expected revision — so no raw Classification command can be constructed here.
     case "classificationAssignmentState":data=AlbumReplicaService.get(MainActivity.this).classificationAssignmentState(p.getString("assetId"));break;
     case "classificationAssignmentSet":data=AlbumReplicaService.get(MainActivity.this).setClassificationAssignment(p.getString("assetId"),p.isNull("classificationId")?null:p.getString("classificationId"));break;
     case "classificationAssignmentSetMany":data=AlbumReplicaService.get(MainActivity.this).setClassificationAssignmentMany(p.getJSONArray("assetIds"),p.isNull("classificationId")?null:p.getString("classificationId"));break;
     // Library Trash: the web supplies only the Asset, `trash`/`restore` and the lifecycle
     // revision it saw; the native outbox owns every protocol field. There is no empty or
     // tombstone operation: emptying the trash stays on the PC.
     case "assetLifecycleState":data=AlbumReplicaService.get(MainActivity.this).assetLifecycleState();break;
     case "assetLifecycleSet":data=AlbumReplicaService.get(MainActivity.this).setAssetLifecycle(p.getString("assetId"),p.getString("command"),p.optLong("seenRevision",0));break;
     case "assetLifecycleDismiss":data=AlbumReplicaService.get(MainActivity.this).dismissAssetLifecycle(p.getString("assetId"));break;
     case "pickerRefresh":PickerLibrary.get(MainActivity.this).refreshManual();data=pickerStatus();break;
     case "openPickerSettings":if(Build.VERSION.SDK_INT<33)throw new UnsupportedOperationException();Intent pickerSettings=new Intent(android.provider.MediaStore.ACTION_PICK_IMAGES_SETTINGS);if(pickerSettings.resolveActivity(getPackageManager())==null)throw new UnsupportedOperationException();runOnUiThread(()->{try{startActivity(pickerSettings);}catch(ActivityNotFoundException ignored){}});data=new JSONObject();break;
     case "configure": String endpoint=NetworkPolicy.endpoint(p.getString("endpoint"),p.optBoolean("allowPrivateHttp",false));String token=p.getString("token");client.validate(endpoint,token,signal);LibraryDocumentsProvider.beginConnectionChange();try{synchronized(LibraryDocumentsProvider.CONNECTION_LOCK){signal.throwIfCanceled();settings.write(endpoint,token,p.optBoolean("allowPrivateHttp",false));refreshLocalStatusHint();client.clearConditional();cancelOtherRequests(signal);if(media!=null)media.clear();PickerLibrary.get(MainActivity.this).reset();
      // A replacement connection clears the old replica and keeps Album reconciliation
      // running. Configuring does not pause the activity, so a bare reset would stop the
      // loop until the user backgrounded and resumed the app.
      AlbumReplicaService.get(MainActivity.this).replaceConnection();LibraryDocumentsProvider.reset(MainActivity.this);exchange().reset();}}finally{LibraryDocumentsProvider.endConnectionChange();} data=connectionStatus();break;
     case "disconnect":LibraryDocumentsProvider.beginConnectionChange();try{synchronized(LibraryDocumentsProvider.CONNECTION_LOCK){signal.throwIfCanceled();cancelOtherRequests(signal);settings.clear();refreshLocalStatusHint();client.clearConditional();if(media!=null)media.clear();PickerLibrary.get(MainActivity.this).reset();AlbumReplicaService.get(MainActivity.this).reset();LibraryDocumentsProvider.reset(MainActivity.this);settings.clearExchangeTokens();exchange().reset();}}finally{LibraryDocumentsProvider.endConnectionChange();}data=connectionStatus();break;
     case "api":{JSONObject connection=connectionFor(p);data=p.optBoolean("conditional")&&p.optString("method","GET").equals("GET")?client.conditionalApiFor(connection,p.getString("path"),signal):client.apiFor(connection,p.getString("path"),p.optString("method","GET"),p.optJSONObject("body"),signal);break;}
     case "bookmarkCommand": String provider=p.getString("provider");String workId=p.getString("providerWorkId");if(!provider.matches("kHentai|heliotrope") || !workId.matches("[0-9A-Za-z_-]{1,64}"))throw new IllegalArgumentException("Invalid bookmark identity");BookmarkCommand.validate(p);JSONObject command=BookmarkCommand.body(p);
      try{data=client.apiFor(connectionFor(p),BookmarkCommand.path(provider,workId),"PUT",command,signal);}
      catch(CloudClient.HttpFailure failure){
       // A revision conflict is a recoverable state, not a failure: it carries the
       // authoritative revision the client must re-base the same intent onto.
       BookmarkCommand.Conflict conflict=BookmarkCommand.conflict(failure.detailObject());
       if(conflict!=null){JSONObject resolved=new JSONObject();resolved.put("conflict",new JSONObject().put("revision",conflict.revision).put("desiredState",conflict.desired));data=resolved;}
       else throw failure;
      }
      break;
     case "openExternal":Uri uri=Uri.parse(p.getString("url"));if(!Arrays.asList("http","https").contains(uri.getScheme()) || uri.getHost()==null || uri.getUserInfo()!=null)throw new Exception();runOnUiThread(()->{try{startActivity(new Intent(Intent.ACTION_VIEW,uri).addCategory(Intent.CATEGORY_BROWSABLE));}catch(ActivityNotFoundException ignored){}});data=new JSONObject();break;
     // File exchange (보내기/받기). Native owns every protocol field, the device id and token.
     case "exchangeState":data=exchange().snapshot();break;
     case "exchangeDevices":data=exchange().refreshNow();break;
     case "exchangeVisible":exchange().setVisible(p.getBoolean("visible"));data=exchange().snapshot();break;
     case "exchangeToken":data=exchange().setToken(p.optString("token","").trim());break;
     case "exchangeSend":data=pickForExchange(p.getString("toDevice"));break;
     case "exchangeSendFolder":data=pickFolderForExchange(p.getString("toDevice"));break;
     case "exchangeRetry":exchange().retry(p.getString("transferId"));data=exchange().snapshot();break;
     case "exchangeCancel":exchange().cancel(p.getString("transferId"));data=exchange().snapshot();break;
     case "exchangeOpen":openExchange(p.getString("transferId"));data=new JSONObject();break;
     case "assetSave":data=AssetExport.save(MainActivity.this,media,p.getString("assetId"),p.optString("mime"),signal);break;
     case "assetShare":startChooser(AssetExport.share(media,p.getString("assetId"),p.optString("mime"),signal),signal);data=new JSONObject();break;
     case "exchangeThumbnail":data=exchange().thumbnail(p.getString("transferId"));break;
     case "copyText":copyText(p.getString("text"),signal);data=new JSONObject();break;
     case "finish":runOnUiThread(()->finish());data=new JSONObject();break;
     default:throw new UnsupportedOperationException();
    }if(startup!=null)startup.status="ok";if(perf!=null)perf.status="ok";if(!signal.isCanceled())reply(id,true,data,null);
   }catch(Exception e){if(!signal.isCanceled())reply(id,false,null,errorMessage(e),e instanceof CloudClient.HttpFailure?((CloudClient.HttpFailure)e).status:null,e instanceof CloudClient.HttpFailure?((CloudClient.HttpFailure)e).detailObject():null);}};
   CancellableDispatch dispatch=new CancellableDispatch(new CancellableDispatch.Cancellation(){
    public boolean isCanceled(){return signal.isCanceled();}
    public void setListener(Runnable listener){signal.setOnCancelListener(listener==null?null:listener::run);}
   },task,status->{if(startup!=null)startup.finish(status);if(prepared[0]!=null)prepared[0].close();active.remove(id,signal);nonEssential.remove(id,signal);if(perf!=null){if(status!=null)perf.status=status;perfPool.remove(perf);perf.finish(payload);}});
   try{
    if(operation.equals("thumbnail"))dispatch.submitPrepared(thumbnailPrepare,mediaLane,()->{
     signal.throwIfCanceled();
     JSONObject p=new JSONObject(payload);
     if(media!=null)prepared[0]=media.prepareThumbnail(p.getString("assetId"),p.optString("revision",""),signal);
    },e->{if(!signal.isCanceled())reply(id,false,null,e instanceof RejectedExecutionException?"요청이 많습니다. 잠시 후 다시 시도해 주세요.":errorMessage(e),null,e instanceof RejectedExecutionException?mediaBusy():null);});
    else dispatch.submit(mediaWork?mediaLane:workers,mediaWork);
   }catch(RejectedExecutionException e){
    // A full media queue means the request never started: the "media_busy" code lets a visible caller retry it later instead of showing it as broken.
    if(!signal.isCanceled())reply(id,false,null,"요청이 많습니다. 잠시 후 다시 시도해 주세요.",null,mediaWork?mediaBusy():null);}
  }
 }
 @Override public void onTrimMemory(int level){if(resumeCover!=null&&(level==TRIM_MEMORY_RUNNING_CRITICAL||level>=TRIM_MEMORY_BACKGROUND))resumeCover.clear();
  // Leaving the app (UI_HIDDEN, and BACKGROUND when it is cached) is not memory pressure: the
  // vault's one-minute background grace (PrivateVault.stopped/resumed) applies there.
  if(vault!=null&&level==TRIM_MEMORY_RUNNING_CRITICAL)vault.lock("메모리가 부족해 잠겼습니다");super.onTrimMemory(level);}
 @Override public void onLowMemory(){if(resumeCover!=null)resumeCover.clear();super.onLowMemory();}
 @Override protected void onActivityResult(int request,int result,Intent data){
  if(request==SomiRepository.LOGIN_REQUEST){if(somi!=null)somi.loginResult(result==RESULT_OK);return;}
  if(request==EXCHANGE_TREE){
   final String target=exchangeTarget;final Uri tree=result==RESULT_OK&&data!=null?data.getData():null;
   if(tree!=null&&target==null)emitExchangeNotice("받는 기기를 다시 선택해 주세요.");
   if(tree!=null&&target!=null)try{workers.execute(()->{try{exchange().sendFolder(tree,target);}catch(ExchangeService.UserError e){emitExchangeNotice(e.getMessage());}catch(Exception e){emitExchangeNotice("폴더를 보낼 준비를 하지 못했습니다.");}});}catch(RejectedExecutionException e){emitExchangeNotice("잠시 후 다시 시도해 주세요.");}
   return;
  }
  if(request==EXCHANGE_PICK){
   final String target=exchangeTarget;final List<Uri> picked=new ArrayList<>();
   if(result==RESULT_OK && data!=null){if(data.getClipData()!=null)for(int i=0;i<data.getClipData().getItemCount();i++)picked.add(data.getClipData().getItemAt(i).getUri());else if(data.getData()!=null)picked.add(data.getData());}
   if(!picked.isEmpty() && target==null)emitExchangeNotice("받는 기기를 다시 선택해 주세요.");
   if(!picked.isEmpty() && target!=null)try{workers.execute(()->{try{exchange().send(picked,target,true);}catch(ExchangeService.UserError e){emitExchangeNotice(e.getMessage());}catch(Exception e){emitExchangeNotice("파일을 보낼 준비를 하지 못했습니다.");}});}catch(RejectedExecutionException e){emitExchangeNotice("잠시 후 다시 시도해 주세요.");}
   return;
  }
  if(vault!=null && vault.picked(request,result,data)){try{workers.execute(()->{try{emit("lakomics-vault",vault.inspect());}catch(Exception ignored){}});}catch(RejectedExecutionException ignored){}return;}
  super.onActivityResult(request,result,data);
 }
 @Override public void onBackPressed(){emit("lakomics-back",null);}
 @Override public void onUserInteraction(){super.onUserInteraction();if(Build.VERSION.SDK_INT>=33)PickerLibrary.get(this).interaction();}
 private void configureWindow(){
  // Fix the WebView bounds before first layout on Android 15 AND earlier releases.
  // Returning from another app or swiping a transient status bar must not resize it.
  if(Build.VERSION.SDK_INT>=30)getWindow().setDecorFitsSystemWindows(false);
  // Older WebViews may not support CSS safe areas: keep the legacy navigation bar
  // outside the content while making only the status bar an overlay.
  else{View decor=getWindow().getDecorView();decor.setSystemUiVisibility(decor.getSystemUiVisibility()|View.SYSTEM_UI_FLAG_LAYOUT_STABLE|View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);}
  getWindow().setStatusBarColor(PAGE_BACKGROUND);getWindow().setNavigationBarColor(PAGE_BACKGROUND);
  getWindow().setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(PAGE_BACKGROUND));
 }
 private void hideStatusBar(){
  if(Build.VERSION.SDK_INT>=30){
   WindowInsets insets=getWindow().getDecorView().getRootWindowInsets();
   if(insets!=null&&!insets.isVisible(WindowInsets.Type.statusBars()))return;
   WindowInsetsController controller=getWindow().getInsetsController();
   if(controller!=null){controller.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);controller.hide(WindowInsets.Type.statusBars());}
  }else if((getWindow().getAttributes().flags&WindowManager.LayoutParams.FLAG_FULLSCREEN)==0)getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
 }
 @Override public void onWindowFocusChanged(boolean focused){super.onWindowFocusChanged(focused);if(focused){hideStatusBar();clipboardHandler.post(clearSecretClip);}}
 @Override protected void onResume(){super.onResume();if(somi!=null)somi.resume();if(vault!=null)vault.resumed();stopped=false;foreground=true;hideStatusBar();if(web==null&&!destroyed)createWebView();if(web!=null){web.resumeTimers();web.onResume();emit("lakomics-resume",null);if(resumeCover!=null)resumeCover.resume(web);if(Build.VERSION.SDK_INT>=33){long step=StartupPerf.clock();PickerLibrary.get(this).resume();StartupPerf.step("pickerFirstResume",step);}}
  // Foreground-only Album replication: this resumes polling and reconciles now, and
  // onPause stops it. Nothing here keeps the device awake or runs in the background.
  AlbumReplicaService.get(this).setListGenerationListener(generation->{try{emit("lakomics-list-generation",new JSONObject().put("generation",generation));}catch(JSONException ignored){}});
  // The status long-poll's signals: the page re-checks only what moved while it is live.
  AlbumReplicaService.get(this).setSignalsListener(detail->emit("lakomics-sync-signals",detail));
  // File exchange works only while an activity is resumed; its arrival signal comes from the pass started next.
  ExchangeService.get(this).setForeground(true);
  // Before start(): the pass and the long-poll stay suspended while there is no network.
  deviceSignals.register();
  AlbumReplicaService.get(this).start();}
 @Override protected void onPause(){if(resumeCover!=null)resumeCover.pause(web);foreground=false;emit("lakomics-pause",null);if(web!=null){web.onPause();web.pauseTimers();}PickerLibrary.get(this).pause();deviceSignals.unregister();AlbumReplicaService.get(this).stop();ExchangeService.get(this).setForeground(false);HttpSessionPerf.log();super.onPause();}
 @Override protected void onStop(){if(vault!=null)vault.stopped();
  // Secret notes lock when the app goes to the background; the WebView drops their content.
  if(notes!=null){notes.lockSecrets();emit("lakomics-notes-locked",null);}stopNonEssential();super.onStop();}
 @Override protected void onDestroy(){destroyed=true;if(somi!=null)somi.close();if(resumeCover!=null)resumeCover.clear();deviceSignals.unregister();if(vault!=null)vault.destroy();AlbumReplicaService.get(this).setListGenerationListener(null);AlbumReplicaService.get(this).setSignalsListener(null);ExchangeService.get(this).removeListener(exchangeListener);if(watchingClips){ClipboardManager clips=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);if(clips!=null)clips.removePrimaryClipChangedListener(secretClipReplaced);watchingClips=false;}stopRequests();workers.shutdownNow();mediaWorkers.shutdownNow();thumbnailPrepare.shutdownNow();thumbnailWorkers.shutdownNow();catalogCoverWorkers.shutdownNow();if(web!=null){web.removeJavascriptInterface("LakomicsNative");web.stopLoading();web.destroy();web=null;}super.onDestroy();}
}
