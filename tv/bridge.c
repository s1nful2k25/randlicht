#include <jni.h>
#include <stdint.h>
#include <stdatomic.h>
#include <unistd.h>
#include <libusb.h>
#include <libuvc/libuvc.h>

extern void *rl_create(uint32_t, const int32_t *);
extern int rl_push(void *,const uint8_t *,size_t);
extern void rl_free(void *);

struct session {
    void *engine;
    atomic_int frames, errors;
    unsigned skip, index;
};

static void receive(uvc_frame_t *frame, void *arg) {
    struct session *s = arg;
    if (!frame->data || frame->frame_format != UVC_FRAME_FORMAT_YUYV ||
        frame->width != 640 || frame->height != 480 || frame->data_bytes != 614400)
        return;
    if(s->skip && (s->index++ % 3))return;
    if (rl_push(s->engine, frame->data, frame->data_bytes))
        atomic_fetch_add(&s->errors,1);
    else atomic_fetch_add(&s->frames,1);
}

// One blocking worker per session. Android owns the granted descriptor.
JNIEXPORT jint JNICALL Java_io_github_s1nful2k25_randlicht_LightService_runNative(
    JNIEnv *env, jobject self, jint fd, jint ip, jintArray config, jint rate) {
    if (!config || (*env)->GetArrayLength(env,config)!=13) return 1;
    jint p[13];
    (*env)->GetIntArrayRegion(env,config,0,13,p);
    jmethodID tick=(*env)->GetMethodID(env,(*env)->GetObjectClass(env,self),"tick","(I)Z");
    if (!tick) return 1;
    struct session s={.engine=rl_create((uint32_t)ip,p)};
    if (!s.engine) return 1;
    uvc_context_t *ctx=NULL;
    uvc_device_handle_t *camera=NULL;
    uvc_stream_ctrl_t ctrl={0};
    int result=0;
    if(p[12]) {
        for(int i=0;i<210;i++){
            if(!(*env)->CallBooleanMethod(env,self,tick,-1)) break;
            if(rl_push(s.engine,NULL,0)){result=6;break;}
            usleep(33333);
        }
    } else {
        if(libusb_set_option(NULL,LIBUSB_OPTION_NO_DEVICE_DISCOVERY,NULL)<0 ||
                uvc_init(&ctx,NULL)<0){result=2;goto done;}
        if(uvc_wrap(fd,ctx,&camera)<0){result=3;goto done;}
        // Prefer reduced USB traffic. Some MS2130 firmware only advertises 30 Hz.
        if(rate!=10 || uvc_get_stream_ctrl_format_size(camera,&ctrl,UVC_FRAME_FORMAT_YUYV,640,480,10)<0 ||
                ctrl.dwFrameInterval<990000 || ctrl.dwFrameInterval>1010000){
            ctrl=(uvc_stream_ctrl_t){0};
            if(uvc_get_stream_ctrl_format_size(camera,&ctrl,UVC_FRAME_FORMAT_YUYV,640,480,30)<0 ||
                ctrl.dwFrameInterval<330000 || ctrl.dwFrameInterval>337000){result=4;goto done;}
            s.skip=rate==10;
        }
        if(uvc_start_streaming(camera,&ctrl,receive,&s,0)<0){result=5;goto done;}
        int last=0,idle=0;
        while(1){
            usleep(100000);
            int n=atomic_load(&s.frames);
            if(!(*env)->CallBooleanMethod(env,self,tick,n))break;
            idle=(n==last)?idle+1:0; last=n;
            if(idle>=40){result=atomic_load(&s.errors)?6:7;break;}
        }
        uvc_stop_streaming(camera);
    }
done:
    if(camera)uvc_close(camera);
    if(ctx)uvc_exit(ctx);
    rl_free(s.engine);
    return result;
}
