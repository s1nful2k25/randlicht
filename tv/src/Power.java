package io.github.s1nful2k25.randlicht;

import java.net.*;
import java.io.*;
import org.json.JSONObject;

// Private IPv4 literal only. Never follow controller redirects.
final class Power {
    static boolean set(String ip,boolean on){
        HttpURLConnection h=null;
        try{
            h=(HttpURLConnection)new URL("http://"+ip+"/json/state").openConnection();
            h.setInstanceFollowRedirects(false);
            h.setConnectTimeout(1200);h.setReadTimeout(1200);
            h.setRequestMethod("POST");h.setDoOutput(true);
            h.setRequestProperty("Content-Type","application/json");
            try(OutputStream s=h.getOutputStream()){
                s.write(("{\"on\":"+on+",\"transition\":0}").getBytes("UTF-8"));
            }
            try(InputStream s=h.getInputStream()){
                ByteArrayOutputStream buf=new ByteArrayOutputStream();
                for(int n;(n=s.read())!=-1 && buf.size()<1024;)buf.write(n);
                return new JSONObject(buf.toString("UTF-8")).optBoolean("success");
            }
        }catch(Exception e){return false;}
        finally{if(h!=null)h.disconnect();}
    }
}
