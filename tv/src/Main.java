package io.github.s1nful2k25.randlicht;

import android.Manifest;
import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.hardware.usb.*;
import android.os.*;
import android.view.*;
import android.widget.*;
import android.text.InputType;

public final class Main extends Activity {
    static final int MINT=0xff67f5cb, TEXT=0xfff1f5fa, MUTED=0xffa8b7c8, INK=0xff0d131d, CARD=0xff192433;
    static final String USB="io.github.s1nful2k25.randlicht.USB";
    final int[] cfg=Boot.defaults();
    final String[] labels={"Oben","Rechts","Unten","Links","Erste Ecke","Laufrichtung","Versatz","Helligkeit","Randtiefe","Glättung","Schwarzschwelle","Schwarze Balken"};
    final int[] max={500,500,500,500,4,1,1999,100,30,95,50,1};
    final String[] corners={"","Oben links","Oben rechts","Unten rechts","Unten links"};
    SharedPreferences prefs;
    LinearLayout panel;
    EditText address;
    TextView live,status,usb;
    UsbManager manager;
    boolean pending,visible;
    final Handler handler=new Handler(Looper.getMainLooper());
    int dp(int n){return Math.round(getResources().getDisplayMetrics().density*n);}
    GradientDrawable bg(int color){
        GradientDrawable g=new GradientDrawable();g.setColor(color);g.setCornerRadius(dp(10));return g;
    }
    TextView label(String name,int size,int color){
        TextView t=new TextView(this);t.setText(name);t.setTextSize(size);t.setTextColor(color);t.setGravity(Gravity.CENTER_VERTICAL);return t;
    }
    void add(LinearLayout parent,View child,int height){
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(-1,dp(height));lp.bottomMargin=dp(6);parent.addView(child,lp);
    }
    void paint(TextView v,boolean focus,boolean primary){
        v.setBackground(bg(focus?MINT:primary?0xff205550:CARD));v.setTextColor(focus?INK:TEXT);
    }
    TextView button(String title,boolean primary,View.OnClickListener click){
        TextView t=label(title,16,TEXT);t.setPadding(dp(16),0,dp(16),0);t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setFocusable(true);t.setClickable(true);t.setOnClickListener(click);
        t.setOnFocusChangeListener((v,f)->paint(t,f,primary));paint(t,false,primary);return t;
    }
    String value(int i){
        switch(i){
            case 4:return corners[cfg[i]];
            case 5:return cfg[i]==1?"Im Uhrzeigersinn":"Gegen Uhrzeigersinn";
            case 11:return cfg[i]==1?"Automatisch":"Aus";
            default:return Integer.toString(cfg[i])+(i>=7&&i<=9?" %":"");
        }
    }
    void adjust(int i,int delta,TextView row){
        int lo=i==4||i==8?1:0;
        int n=cfg[i]+delta;
        if(i==5||i==11)n=1-cfg[i];
        if(i==4)n=n>4?1:n<1?4:n;
        cfg[i]=Math.max(lo,Math.min(max[i],n));
        prefs.edit().putInt("p"+i,cfg[i]).apply();
        row.setText(labels[i]+"     ‹  "+value(i)+"  ›");
    }
    void option(String key,String title){
        TextView t=button("",false,v->{
            boolean value=!prefs.getBoolean(key,true);
            prefs.edit().putBoolean(key,value).apply();
            ((TextView)v).setText(title+(value?"    Ein":"    Aus"));
        });
        t.setText(title+(prefs.getBoolean(key,true)?"    Ein":"    Aus"));
        add(panel,t,41);
    }
    void group(String name){
        TextView title=label(name,12,MINT);title.setLetterSpacing(.14f);add(panel,title,30);
    }
    public void onCreate(Bundle b){
        super.onCreate(b);
        manager=getSystemService(UsbManager.class);
        prefs=getSharedPreferences("tv",MODE_PRIVATE);
        for(int i=0;i<12;i++)cfg[i]=prefs.getInt("p"+i,cfg[i]);
        LinearLayout root=new LinearLayout(this);
        root.setBackgroundColor(INK);root.setPadding(dp(44),dp(26),dp(44),dp(20));
        LinearLayout left=new LinearLayout(this);left.setOrientation(LinearLayout.VERTICAL);
        left.setPadding(0,0,dp(35),0);
        root.addView(left,new LinearLayout.LayoutParams(0,-1,46));
        TextView brand=label("R A N D L I C H T    /    TV",13,MINT);brand.setTypeface(Typeface.DEFAULT_BOLD);
        add(left,brand,28);
        TextView heading=label("Filmlicht",34,TEXT);heading.setTypeface(Typeface.DEFAULT_BOLD);add(left,heading,52);
        View preview=new View(this){
            protected void onDraw(Canvas c){
                float w=getWidth(),h=getHeight(),r=dp(9);
                Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
                p.setShader(new LinearGradient(0,h,w,0,new int[]{0xff184967,0xff377e89,0xfffeae79,0xffa474a8},null,Shader.TileMode.CLAMP));
                c.drawRoundRect(0,0,w,h,r,r,p);
                p.setShader(null);p.setColor(0xffffebbc);c.drawCircle(w*.69f,h*.48f,h*.18f,p);
                for(int i=0;i<3;i++){
                    Path path=new Path();path.moveTo(0,h);
                    for(int x=0;x<=100;x++){
                        float y=(float)(.54+.14*i+.09*Math.sin(x*.099+i*3)+.04*Math.sin(x*.21+i));
                        path.lineTo(x*w/100,y*h);
                    }
                    path.lineTo(w,h);path.close();p.setColor(new int[]{0x99445169,0xff233951,0xff122332}[i]);c.drawPath(path,p);
                }
                p.setColor(0xff080e16);c.drawRect(0,h*.90f,w,h,p);
            }
        };
        left.addView(preview,new LinearLayout.LayoutParams(-1,0,1));
        usb=label("",13,MUTED);add(left,usb,30);
        status=label("",15,TEXT);add(left,status,40);
        live=button("Live starten",true,v->{
            if(LightService.running)startService(new Intent(this,LightService.class).setAction("stop"));
            else begin(false);
        });add(left,live,46);
        String[] modes={"Adaptiv · 10 / 30 FPS","Kino · nur bei Medienton","Dauerbetrieb · 30 FPS"};
        add(left,button(modes[prefs.getInt("mode",0)],false,v->{
            int mode=(prefs.getInt("mode",0)+1)%modes.length;
            prefs.edit().putInt("mode",mode).apply();
            ((TextView)v).setText(modes[mode]);
        }),42);
        add(left,button("LED-Anordnung testen",false,v->begin(true)),42);
        ScrollView scroll=new ScrollView(this);scroll.setVerticalScrollBarEnabled(false);
        root.addView(scroll,new LinearLayout.LayoutParams(0,-1,54));
        panel=new LinearLayout(this);panel.setOrientation(LinearLayout.VERTICAL);scroll.addView(panel);
        group("01   WLED  /  LOKALE IPv4");
        address=new EditText(this);address.setSingleLine();address.setTextSize(17);address.setTextColor(TEXT);
        address.setHint("IP-Adresse eingeben");address.setHintTextColor(MUTED);
        address.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_URI);
        address.setText(prefs.getString("ip",""));add(panel,address,46);
        for(int i=0;i<12;i++){
            if(i==0)group("02   LEDS  /  VON VORNE GESEHEN");
            if(i==7)group("03   BILD  /  FILMPROFIL");
            final int k=i;
            TextView t=button(labels[i]+"     ‹  "+value(i)+"  ›",false,v->adjust(k,1,(TextView)v));
            t.setOnKeyListener((v,key,e)->{
                if(key!=KeyEvent.KEYCODE_DPAD_LEFT&&key!=KeyEvent.KEYCODE_DPAD_RIGHT)return false;
                if(key==KeyEvent.KEYCODE_DPAD_LEFT && e.getRepeatCount()==0 && e.isAltPressed())return false;
                if(e.getAction()==KeyEvent.ACTION_DOWN){
                    int step=e.getRepeatCount()>12&&max[k]>=100?5:1;
                    if(e.getRepeatCount()==0||max[k]>4)adjust(k,key==KeyEvent.KEYCODE_DPAD_LEFT?-step:step,t);
                }
                return true;
            });
            add(panel,t,41);
        }
        group("04   START UND STANDBY");
        option("auto","Autostart");
        option("off","WLED im Standby ausschalten");
        option("resume","Nach Standby fortsetzen");
        option("usb","USB erneut verbinden");
        String delay="Ausschaltverzögerung    ";
        add(panel,button(delay+prefs.getInt("delay",5)+" s",false,v->{
            int n=(prefs.getInt("delay",5)+5)%35;
            prefs.edit().putInt("delay",n).apply();
            ((TextView)v).setText(delay+n+" s");
        }),41);
        add(panel,button("Zurück zur Steuerung",false,v->live.requestFocus()),44);
        add(panel,label("Links / rechts ändern · Neustart übernimmt Werte",13,MUTED),32);
        setContentView(root);live.requestFocus();
        IntentFilter f=new IntentFilter(USB);
        if(Build.VERSION.SDK_INT>=33)registerReceiver(permission,f,RECEIVER_NOT_EXPORTED);
        else registerReceiver(permission,f);
    }
    void note(String s){Toast.makeText(this,s,Toast.LENGTH_LONG).show();}
    void save(){
        String s=address.getText().toString().trim();
        if(LightService.address(s)!=0)prefs.edit().putString("ip",s).apply();
    }
    void begin(boolean test){
        if(LightService.running){note("Zuerst die Ausgabe stoppen");return;}
        int ip=LightService.address(address.getText().toString());
        if(ip==0){note("Lokale IPv4-Adresse von WLED eingeben");address.requestFocus();return;}
        if(cfg[6]>=cfg[0]+cfg[1]+cfg[2]+cfg[3]){note("LED-Anzahl und Versatz prüfen");return;}
        save();
        if(!test){
            UsbDevice device=LightService.card(manager);
            if(device==null){note("MS2130 nicht erkannt · USB-Hub prüfen");return;}
            if(checkSelfPermission(Manifest.permission.CAMERA)!=PackageManager.PERMISSION_GRANTED){
                requestPermissions(new String[]{Manifest.permission.CAMERA},7);return;
            }
            if(!manager.hasPermission(device)){
                manager.requestPermission(device,PendingIntent.getBroadcast(this,5,new Intent(USB).setPackage(getPackageName()),PendingIntent.FLAG_IMMUTABLE));return;
            }
        }
        cfg[12]=test?1:0;
        Intent intent=new Intent(this,LightService.class).putExtra("cfg",cfg.clone()).putExtra("ip",ip);
        if(test && Build.VERSION.SDK_INT<34)startService(intent);
        else startForegroundService(intent);
    }
    final BroadcastReceiver permission=new BroadcastReceiver(){
        public void onReceive(Context c,Intent i){
            UsbDevice d=LightService.card(manager);
            if(LightService.running)return;
            if(d!=null&&manager.hasPermission(d))resumeLive();else note("USB-Zugriff nicht erteilt");
        }
    };
    void resumeLive(){if(visible)begin(false);else pending=true;}
    public void onRequestPermissionsResult(int code,String[] p,int[] result){
        super.onRequestPermissionsResult(code,p,result);
        if(code==7 && result.length>0 && result[0]==PackageManager.PERMISSION_GRANTED)resumeLive();
        else note("Die USB-Karte benötigt Kamerazugriff");
    }
    final Runnable update=new Runnable(){
        public void run(){
            boolean on=LightService.running;
            usb.setText(LightService.card(manager)==null?"MS2130  ·  Nicht verbunden":"MS2130  ·  640 × 480  /  YUY2");
            live.setText(on?"Stoppen":"Live starten");
            status.setText(LightService.status);
            handler.postDelayed(this,1000);
        }
    };
    protected void onResume(){super.onResume();visible=true;update.run();if(pending){pending=false;begin(false);}}
    protected void onPause(){visible=false;handler.removeCallbacks(update);save();super.onPause();}
    protected void onDestroy(){unregisterReceiver(permission);super.onDestroy();}
}
