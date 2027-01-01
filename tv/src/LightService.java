package io.github.s1nful2k25.randlicht;

import android.app.*;
import android.content.*;
import android.content.pm.ServiceInfo;
import android.hardware.usb.*;
import android.os.*;

public final class LightService extends Service {
    static { System.loadLibrary("randlicht"); }
    static volatile boolean running;
    static volatile String status="Bereit";
    static final String CHANNEL="sync";
    private volatile boolean stopping;
    private Thread worker;
    private boolean testing;
    private long start;
    private int count;
    private native int runNative(int fd,int ip,int[] config,int rate);

    static UsbDevice card(UsbManager manager){
        for(UsbDevice d:manager.getDeviceList().values())
            if(d.getVendorId()==0x345f && d.getProductId()==0x2130)return d;
        return null;
    }
    static int address(String host){
        String[] parts=host.trim().split("[.]",-1);
        if(parts.length!=4)return 0;
        int ip=0;
        for(String p:parts){
            if(!p.matches("[0-9]{1,3}") || Integer.parseInt(p)>255)return 0;
            ip=ip<<8|Integer.parseInt(p);
        }
        return ip>>>24==10 || ip>>>20==0xac1 || ip>>>16==0xc0a8 || ip>>>16==0xa9fe ? ip:0;
    }
    private SharedPreferences prefs;
    private PowerManager pm;
    private PowerManager.WakeLock hold;
    private volatile boolean asleep,detached;
    private volatile long offAt;
    private boolean asked;
    private void screen(boolean sleep){
        if(sleep==asleep)return;
        if(sleep){
            int delay=prefs.getInt("delay",5);
            hold.acquire((delay+15)*1000L);
            offAt=SystemClock.elapsedRealtime()+delay*1000L;
        }
        asleep=sleep;
        android.util.Log.i("Randlicht",sleep?"Standby":"Wake");
        synchronized(this){notifyAll();}
    }
    private final BroadcastReceiver events=new BroadcastReceiver(){
        public void onReceive(Context c,Intent i){
            String a=i.getAction();
            if(Intent.ACTION_SCREEN_OFF.equals(a))screen(true);
            if(Intent.ACTION_SCREEN_ON.equals(a))screen(false);
            if(UsbManager.ACTION_USB_DEVICE_DETACHED.equals(a)){
                UsbDevice d=i.getParcelableExtra(UsbManager.EXTRA_DEVICE);
                if(d!=null && d.getVendorId()==0x345f && d.getProductId()==0x2130){
                    detached=true;asked=false;
                }
            }
        }
    };
    public void onCreate(){
        super.onCreate();
        prefs=getSharedPreferences("tv",MODE_PRIVATE);
        pm=getSystemService(PowerManager.class);
        hold=pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK,"Randlicht:power");
        hold.setReferenceCounted(false);
        IntentFilter filter=new IntentFilter(UsbManager.ACTION_USB_DEVICE_DETACHED);
        filter.addAction(Intent.ACTION_SCREEN_OFF);filter.addAction(Intent.ACTION_SCREEN_ON);
        if(Build.VERSION.SDK_INT>=33)registerReceiver(events,filter,RECEIVER_NOT_EXPORTED);
        else registerReceiver(events,filter);
        screen(!pm.isInteractive());
    }
    private synchronized void pause(long ms){
        if(!stopping)try{wait(ms);}catch(InterruptedException e){stopping=true;}
    }
    private void release(){if(hold.isHeld())hold.release();}
    private int rate=30,slow,samples;
    private long nextPoll,quietSince=-1,audioSince=-1,retryAfter;
    private boolean switchRate,recover;
    private int target(){
        int mode=prefs.getInt("mode",0);
        if(mode==2){audioSince=quietSince=-1;return 30;}
        long now=SystemClock.elapsedRealtime();
        if(getSystemService(android.media.AudioManager.class).isMusicActive()){
            if(audioSince<0)audioSince=now;
            // Do not open USB on isolated menu sounds or seek feedback.
            if(now-audioSince>=1500 || (quietSince>=0 && now-quietSince<3500)){
                quietSince=now;
                return 30;
            }
        }else audioSince=-1;
        // Keep capture across short pauses or changes of audio track.
        if(quietSince>=0 && now-quietSince<3500)return 30;
        return mode==1?0:10;
    }
    private void loop(int ip,int[] cfg){
        android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND);
        String host=(ip>>>24)+"."+((ip>>>16)&255)+"."+((ip>>>8)&255)+"."+(ip&255);
        UsbManager m=getSystemService(UsbManager.class);
        boolean wake=prefs.getBoolean("dark",false);
        while(!stopping){
            if(asleep){
                status="Standby";audioSince=quietSince=-1;
                while(!stopping && asleep && SystemClock.elapsedRealtime()<offAt)pause(100);
                if(!asleep||stopping)continue;
                if(prefs.getBoolean("off",true)){
                    wake=true;prefs.edit().putBoolean("dark",true).commit();
                    for(int i=0;i<4 && asleep && !stopping;i++){
                        if(Power.set(host,false)){android.util.Log.i("Randlicht","WLED off");break;}
                        pause(700);
                    }
                }
                release();
                if(!prefs.getBoolean("resume",true))break;
                synchronized(this){
                    while(asleep&&!stopping)pause(60000);
                }
                continue;
            }
            release();
            if(detached && !prefs.getBoolean("usb",true))break;
            detached=false;
            UsbDevice d=card(m);
            if(d==null){
                status="Warte auf MS2130";
                if(!prefs.getBoolean("usb",true))break;
                pause(2000);continue;
            }
            if(!m.hasPermission(d)){
                status="USB-Zugriff erlauben";
                if(!asked && checkSelfPermission(android.Manifest.permission.CAMERA)==0){
                    asked=true;
                    m.requestPermission(d,PendingIntent.getBroadcast(this,6,new Intent(Main.USB).setPackage(getPackageName()),PendingIntent.FLAG_IMMUTABLE));
                }
                pause(2000);continue;
            }
            if(getSystemService(android.net.ConnectivityManager.class).getActiveNetwork()==null){
                status="Warte auf Netzwerk";pause(2000);continue;
            }
            rate=target();
            if(rate==0){
                if(!wake || !prefs.getBoolean("cinemaIdle",false)){
                    status="Kino · warte auf Wiedergabe";
                    android.util.Log.i("Randlicht",status);
                    if(!Power.set(host,false)){pause(3000);continue;}
                    wake=true;
                    prefs.edit().putBoolean("dark",true).putBoolean("cinemaIdle",true).apply();
                }
                status="Kino · warte auf Wiedergabe";
                pause(500);continue;
            }
            if(wake){
                if(!Power.set(host,true)){status="Warte auf WLED";pause(2000);continue;}
                prefs.edit().remove("dark").remove("cinemaIdle").apply();wake=false;
                android.util.Log.i("Randlicht","WLED on");
            }
            if(asleep||stopping)continue;
            status="Verbinde USB …";
            switchRate=recover=false;
            slow=samples=0;
            nextPoll=0;
            try{status=stream(ip,cfg,false);}
            catch(RuntimeException e){status="USB-Zugriff fehlgeschlagen";}
            if(switchRate)continue;
            if(recover)status="Bildrate niedrig · USB-Neustart";
            if(!asleep&&!stopping){
                android.util.Log.i("Randlicht",status);
                if(!prefs.getBoolean("usb",true)&&!status.contains("Netzwerk"))break;
                pause(2000);
            }
        }
    }

    public IBinder onBind(Intent intent){return null;}
    public int onStartCommand(Intent intent,int flags,int id){
        if(intent==null){Boot.resume(this,"restart");return START_NOT_STICKY;}
        if("stop".equals(intent.getAction())){
            if(!testing)prefs.edit().putBoolean("armed",false).commit();
            stopping=true; synchronized(this){notifyAll();}
            if(worker==null)stopSelf();
            return START_NOT_STICKY;
        }
        if(worker!=null)return START_NOT_STICKY;
        int[] cfg=intent.getIntArrayExtra("cfg");
        int ip=intent.getIntExtra("ip",0);
        boolean test=testing=cfg[12]!=0;
        NotificationManager nm=getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel(CHANNEL,"Randlicht",NotificationManager.IMPORTANCE_LOW));
        PendingIntent stop=PendingIntent.getService(this,1,new Intent(this,LightService.class).setAction("stop"),PendingIntent.FLAG_IMMUTABLE);
        Notification n=new Notification.Builder(this,CHANNEL).setSmallIcon(R.drawable.icon)
            .setOngoing(true).setContentTitle("Randlicht TV").setContentText(test?"Lichttest":"USB · 640 × 480 · YUY2")
            .setContentIntent(PendingIntent.getActivity(this,0,new Intent(this,Main.class),PendingIntent.FLAG_IMMUTABLE))
            .addAction(new Notification.Action.Builder(android.R.drawable.ic_media_pause,"Stoppen",stop).build()).build();
        try{
            if(test && Build.VERSION.SDK_INT<34){ /* short user-initiated test */ }
            else if(Build.VERSION.SDK_INT>=30)startForeground(1,n,test?ServiceInfo.FOREGROUND_SERVICE_TYPE_SHORT_SERVICE:
                ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE);
            else startForeground(1,n);
        }catch(RuntimeException e){status="Dienst blockiert · Berechtigungen prüfen";stopSelf();return START_NOT_STICKY;}
        if(!test)prefs.edit().putBoolean("armed",true).commit();
        status=test?"Lichttest · 7 Sekunden":"Verbinde USB …";running=true;
        worker=new Thread(()->{
            try{
                if(test)status=stream(ip,cfg,true);
                else loop(ip,cfg);
            }catch(RuntimeException e){android.util.Log.w("Randlicht","USB",e);status="USB-Zugriff fehlgeschlagen";}
            finally{release();if(stopping)status="Bereit";stopSelf();}
        },"Randlicht-UVC");
        worker.start();
        return test?START_NOT_STICKY:START_STICKY;
    }
    private String stream(int ip,int[] cfg,boolean test){
        UsbManager m=getSystemService(UsbManager.class);
        UsbDevice d=card(m);
        if(!test && (d==null||!m.hasPermission(d)))return "USB-Freigabe fehlt";
        UsbDeviceConnection conn=test?null:m.openDevice(d);
        try{
            if(!test && conn==null)return "USB-Gerät belegt";
            count=0; start=SystemClock.elapsedRealtime();
            int rc=runNative(test?-1:conn.getFileDescriptor(),ip,cfg,rate);
            return new String[]{"Bereit","LED-Anordnung oder Netzwerk prüfen","USB-Initialisierung fehlgeschlagen",
                "USB-Karte belegt oder nicht verfügbar","YUY2 640 × 480 / 30 fehlt","USB-Stream startet nicht",
                "DDP-Netzwerkfehler","Keine vollständigen YUY2-Bilder"}[rc];
        }finally{
            if(conn!=null)conn.close();
        }
    }
    boolean tick(int frames){
        long now=SystemClock.elapsedRealtime();
        if(frames>=0 && now>=nextPoll){
            nextPoll=now+500;
            if(target()!=rate){switchRate=true;return false;}
        }
        if(frames>=0 && now-start>=1000){
            status="Live · "+Math.round((frames-count)*1000.0/(now-start))+" FPS";
            ++samples;
            if(samples==2 || samples%60==0)android.util.Log.i("Randlicht",status);
            slow=(frames-count)*2000L<rate*(now-start)?slow+1:0;
            if(slow>=6 && now>=retryAfter){
                retryAfter=now+60000;
                recover=true;
                return false;
            }
            count=frames;start=now;
        }
        return !stopping&&!asleep&&!detached;
    }
    public void onDestroy(){
        stopping=true;running=false;synchronized(this){notifyAll();}unregisterReceiver(events);
        super.onDestroy();
    }
}
