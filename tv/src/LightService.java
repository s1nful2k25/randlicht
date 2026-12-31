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
    private long start;
    private int count;
    private native int runNative(int fd,int ip,int[] config);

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
    private final BroadcastReceiver unplug=new BroadcastReceiver(){
        public void onReceive(Context c,Intent i){
            UsbDevice device=i.getParcelableExtra(UsbManager.EXTRA_DEVICE);
            if(device!=null && device.getVendorId()==0x345f && device.getProductId()==0x2130){
                status="USB getrennt";stopping=true;
            }
        }
    };
    public void onCreate(){
        super.onCreate();
        IntentFilter filter=new IntentFilter(UsbManager.ACTION_USB_DEVICE_DETACHED);
        if(Build.VERSION.SDK_INT>=33)registerReceiver(unplug,filter,RECEIVER_NOT_EXPORTED);
        else registerReceiver(unplug,filter);
    }
    public IBinder onBind(Intent intent){return null;}
    public int onStartCommand(Intent intent,int flags,int id){
        if("stop".equals(intent.getAction())){
            stopping=true;
            if(worker==null)stopSelf();
            return START_NOT_STICKY;
        }
        if(worker!=null)return START_NOT_STICKY;
        int[] cfg=intent.getIntArrayExtra("cfg");
        int ip=intent.getIntExtra("ip",0);
        boolean test=cfg[12]!=0;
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
                ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE|ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA);
            else startForeground(1,n);
        }catch(RuntimeException e){status="Dienst blockiert · Berechtigungen prüfen";stopSelf();return START_NOT_STICKY;}
        status=test?"Lichttest · 7 Sekunden":"Verbinde USB …";running=true;
        worker=new Thread(()->{
            String result;
            try{result=stream(ip,cfg,test);}
            catch(RuntimeException e){result="USB-Zugriff fehlgeschlagen";}
            if(!stopping || !"USB getrennt".equals(status))status=result;
            stopSelf();
        },"Randlicht-UVC");
        worker.start();
        return START_NOT_STICKY;
    }
    private String stream(int ip,int[] cfg,boolean test){
        UsbManager m=getSystemService(UsbManager.class);
        UsbDevice d=card(m);
        if(!test && (d==null||!m.hasPermission(d)))return "USB-Freigabe fehlt";
        UsbDeviceConnection conn=test?null:m.openDevice(d);
        try{
            if(!test && conn==null)return "USB-Gerät belegt";
            start=SystemClock.elapsedRealtime();
            int rc=runNative(test?-1:conn.getFileDescriptor(),ip,cfg);
            return new String[]{"Bereit","LED-Anordnung oder Netzwerk prüfen","USB-Initialisierung fehlgeschlagen",
                "USB-Karte belegt oder nicht verfügbar","YUY2 640 × 480 / 30 fehlt","USB-Stream startet nicht",
                "DDP-Netzwerkfehler","Keine vollständigen YUY2-Bilder"}[rc];
        }finally{
            if(conn!=null)conn.close();
        }
    }
    boolean tick(int frames){
        long now=SystemClock.elapsedRealtime();
        if(frames>=0 && now-start>=1000){
            status="Live · "+Math.round((frames-count)*1000.0/(now-start))+" FPS";
            count=frames;start=now;
        }
        return !stopping;
    }
    public void onDestroy(){
        stopping=true;running=false;unregisterReceiver(unplug);
        super.onDestroy();
    }
}
