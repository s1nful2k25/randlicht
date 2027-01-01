package io.github.s1nful2k25.randlicht;

import android.app.Activity;
import android.content.*;
import android.hardware.usb.*;
import android.os.Bundle;
import android.util.Log;

public final class Boot extends BroadcastReceiver {
    static int[] defaults(){return new int[]{40,22,40,22,1,1,0,65,12,40,8,1,0};}
    static void resume(Context c,String reason){
        SharedPreferences p=c.getSharedPreferences("tv",0);
        if(!p.getBoolean("armed",false)||!p.getBoolean("auto",true))return;
        int ip=LightService.address(p.getString("ip",""));
        if(ip==0)return;
        int[] cfg=defaults();
        for(int i=0;i<12;i++)cfg[i]=p.getInt("p"+i,cfg[i]);
        try{
            Log.i("Randlicht","Auto: "+reason);
            c.startForegroundService(new Intent(c,LightService.class).putExtra("ip",ip).putExtra("cfg",cfg));
        }catch(RuntimeException e){Log.w("Randlicht","Auto start blocked",e);}
    }
    public void onReceive(Context c,Intent i){
        if(Intent.ACTION_BOOT_COMPLETED.equals(i.getAction())||Intent.ACTION_MY_PACKAGE_REPLACED.equals(i.getAction()))
            resume(c,i.getAction());
    }
    public static final class Attach extends Activity {
        protected void onCreate(Bundle b){
            super.onCreate(b);
            UsbManager m=getSystemService(UsbManager.class);
            UsbDevice d=LightService.card(m);
            if(UsbManager.ACTION_USB_DEVICE_ATTACHED.equals(getIntent().getAction()) &&
                d!=null && m.hasPermission(d) && getSharedPreferences("tv",0).getBoolean("usb",true))
                resume(this,"USB");
            finish();
        }
    }
}
