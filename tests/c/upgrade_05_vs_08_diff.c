/* Differential check used by UPGRADING.md (0.5.0 -> 0.8.0). Build once against the v0.5.0 header, run against each
   library: gcc -I<v0.5.0>/include harness.c -o harness -L<lib> -lrenhdrum -lm; then
   env -i HOME=/tmp/empty XDG_CONFIG_HOME=/tmp/empty LD_LIBRARY_PATH=<lib dir> ./harness > out-<tag>.txt  and diff the two outputs. */
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <math.h>
#include "renhdrum.h"   /* v0.5.0 header: only 0.5 symbols are used */

static unsigned long long fnv(const void *p, size_t n, unsigned long long h){const unsigned char*b=p;for(size_t i=0;i<n;i++){h^=b[i];h*=1099511628211ULL;}return h;}
#define H0 1469598103934665603ULL

static void pset(const char*tag,const RenHdcSettings*s){
 printf("%s enabled=%d usb_int=%d bt_level=%d usb_auto_slow=%d sync_in=%d click=%d sync_bt=%d no_queue=%d pause=%d env5=%d fip=%d fbb=%d bt_after=%d crisp=%d bt_crisp=%d bt_fast=%d\n",tag,
 s->enabled,s->usb_interval_ms,s->bluetooth_level,s->usb_auto_slow,s->sync_to_input,s->click_pulse,s->sync_bluetooth,s->usb_no_queue,s->usb_pause_ms,s->envelope_5ms,s->frequency_in_packet,s->frequency_both_bands,s->bt_after_input,s->crisp_notes,s->bt_crisp_notes,s->bt_fast);}
static void pcfg(const char*tag,const RenHdcConfig*c){
 printf("%s hd=%d usb_int=%d bt_lvl=%d auto_slow=%d noq=%d env5=%d fip=%d fbb=%d bt_after=%d bt_fast=%d crisp=%d bt_crisp=%d sync_in=%d click=%d sync_bt=%d sync_auto_slow=%d strong=%.3f weak=%.3f rumble=%d trig=%d ds_hapt=%d ds_vol=%d ds_crisp=%d ds_bt_crisp=%d ds_hd_off=%d\n",tag,
 c->enable_hd_rumble,c->hd_rumble_usb_interval_ms,c->hd_rumble_bluetooth_level,c->hd_rumble_usb_auto_slow,c->hd_rumble_experimental_usb_no_queue,c->hd_rumble_experimental_envelope_5ms,c->hd_rumble_experimental_frequency_in_packet,c->hd_rumble_experimental_frequency_both_bands,c->hd_rumble_experimental_bt_after_input,c->hd_rumble_experimental_bt_fast,c->hd_rumble_experimental_crisp_notes,c->hd_rumble_experimental_bt_crisp_notes,c->hd_rumble_experimental_sync_to_input,c->hd_rumble_experimental_click_pulse,c->hd_rumble_experimental_sync_bluetooth,c->hd_rumble_sync_auto_slow,c->strong_rumble,c->weak_rumble,c->enable_rumble,c->enable_adaptive_triggers,c->enable_dualsense_haptics,c->dualsense_haptics_volume,c->dualsense_crisp_notes,c->dualsense_bt_crisp_notes,c->dualsense_hd_haptics_off);}

static float amp_at(int ms){ /* weak (0.03-0.15) phase then strong hits */
 if(ms<100) return 0.02f+0.0013f*ms; if(ms<200) return 0.6f; if(ms<300) return 0.25f; return 0.0f; }

static void engine_run(const char*tag,bool bt,bool pro,int nx2){
 renhdrum_set_nx2_mode(nx2);
 RenHdcSettings s; renhdrum_settings_default(&s);
 RenHdcEngine*e=renhdrum_engine_create(bt,pro); renhdrum_engine_apply_settings(e,&s);
 unsigned long long h=H0; int pk=0,last=-1; unsigned char pkt[10];
 for(int us=0; us<=2000000; us+=1000){
   int ms=us/1000;
   if(ms<300 && ms%5==0){ float a=amp_at(ms);
     renhdrum_engine_push_half_sample(e,us,false,a,160.f,a*0.8f,320.f);
     renhdrum_engine_push_half_sample(e,us,true,a*0.5f,160.f,a*0.4f,320.f);}
   memset(pkt,0,10); int rc=renhdrum_engine_tick(e,us,pkt);
   if(rc>0){pk++; last=ms; h=fnv(pkt,10,h); h=fnv(&ms,sizeof ms,h);}
 }
 printf("%s packets=%d last_packet_ms=%d hash=%016llx\n",tag,pk,last,h);
 renhdrum_engine_destroy(e); renhdrum_set_nx2_mode(0);
}

int main(void){
 printf("version=0x%06x\n",renhdrum_version());
 RenHdcSettings s; memset(&s,0,sizeof s); renhdrum_settings_default(&s); pset("settings_default",&s);
 memset(&s,0,sizeof s); renhdrum_settings_resolve_pure(NULL,&s); pset("resolve_pure(NULL)",&s);
 memset(&s,0,sizeof s); renhdrum_settings_resolve(NULL,&s); pset("resolve(NULL)",&s);
 int32_t n=0,stride=0; const RenHdcOption*base=renhdrum_options(&n,&stride);
 printf("options count=%d stride=%d sizeof05=%zu\n",n,stride,sizeof(RenHdcOption));
 RenHdcStore*st=renhdrum_store_create();
 for(int i=0;i<n;i++){const RenHdcOption*o=(const RenHdcOption*)((const char*)base+(size_t)i*stride);
   int32_t v=-999; renhdrum_store_get(st,o->key,&v);
   printf("opt %2d %-34s kind=%d min=%d max=%d step=%d def=%d store=%d dev=%u tier=%d link=%d req=%d label=\"%s\" choices=\"%s\"\n",i,o->key,o->kind,o->min,o->max,o->step,o->def,v,o->devices,o->tier,o->link,o->requires_row,o->label,o->choices);}
 bool rec=false; renhdrum_store_is_recommended(st,&rec); printf("store_is_recommended=%d\n",rec);
 RenHdcConfig c; memset(&c,0,sizeof c); renhdrum_store_to_config(st,&c); pcfg("store_to_config(default)",&c);
 memset(&s,0,sizeof s); renhdrum_settings_resolve_pure(&c,&s); pset("resolve_pure(store cfg)",&s);
 for(int k=0;k<6;k++){RenHdcConfig pc; memset(&pc,0,sizeof pc); int rc=renhdrum_preset_apply(k,&pc); int32_t d=-9; int rd=renhdrum_preset_detect(&pc,&d);
   printf("preset %d rc=%d detect_rc=%d detect=%d ",k,rc,rd,d); pcfg("",&pc);}
 float probes[]={-1.f,0.f,0.01f,0.05f,0.1f,0.3f,0.5f,1.f,2.f,NAN};
 for(int i=0;i<10;i++) printf("shape_amplitude(%g)=%g\n",probes[i],renhdrum_store_shape_amplitude(st,probes[i]));
 printf("shape_amplitude(NULL store,0.5)=%g\n",renhdrum_store_shape_amplitude(NULL,0.5f));
 /* null / bad args */
 printf("null: default=%d resolve=%d store_get=%d store_set_unknown=%d engine_tick_null=%d\n",renhdrum_settings_default(NULL),renhdrum_settings_resolve_pure(NULL,NULL),renhdrum_store_get(NULL,"gain",NULL),renhdrum_store_set(st,"no_such_key",1),renhdrum_engine_tick(NULL,0,NULL));
 engine_run("engine usb pro nx2=0",false,true,0);
 engine_run("engine usb pro nx2=2",false,true,2);
 engine_run("engine bt  pro nx2=0",true,true,0);
 engine_run("engine bt  pro nx2=2",true,true,2);
 engine_run("engine usb joycon nx2=0",false,false,0);
 for(int nx=0;nx<=2;nx+=2){ renhdrum_set_nx2_mode(nx);
   RenHdcXboxRumble*x=renhdrum_xbox_rumble_create(false); unsigned long long h=H0; int sends=0,last=-1; uint16_t m[4];
   for(int us=0;us<=2000000;us+=1000){int ms=us/1000; if(ms<300&&ms%5==0){float a=amp_at(ms); renhdrum_xbox_rumble_push_half_sample(x,us,false,a,160,a*0.8f,320); renhdrum_xbox_rumble_push_half_sample(x,us,true,a*0.5f,160,a*0.4f,320);}
     memset(m,0,sizeof m); if(renhdrum_xbox_rumble_tick(x,us,m)==1){sends++;last=ms;h=fnv(m,sizeof m,h);} }
   printf("xbox_rumble nx2=%d sends=%d last_ms=%d hash=%016llx\n",nx,sends,last,h); renhdrum_xbox_rumble_destroy(x);
   RenHdcXboxDirect*d=renhdrum_xbox_direct_create(); h=H0; int masks=0;
   for(int us=0;us<=1000000;us+=5000){float a=amp_at(us/1000); int r=renhdrum_xbox_direct_push(d,st,us,false,a,a*0.8f,true,m); if(r>0){masks++;h=fnv(m,sizeof m,h);} r=renhdrum_xbox_direct_tick(d,us+2500,true,m); if(r>0){masks++;h=fnv(m,sizeof m,h);} }
   printf("xbox_direct nx2=%d outputs=%d hash=%016llx\n",nx,masks,h); renhdrum_xbox_direct_destroy(d);
   renhdrum_set_nx2_mode(0);}
 for(int nx=0;nx<=2;nx+=2){ renhdrum_set_nx2_mode(nx);
  RenHdcDualSenseDsp*dsp=renhdrum_dualsense_dsp_create(100,false); static float buf[480*4]; unsigned long long h=H0; double peak=0;
  for(int blk=0;blk<60;blk++){float a=amp_at(blk*10); renhdrum_dualsense_dsp_set_target(dsp,a,160,a*0.8f,320,a*0.5f,160,a*0.4f,320); renhdrum_dualsense_dsp_fill_f32(dsp,buf,480); for(int i=0;i<480*4;i++){if(fabs(buf[i])>peak)peak=fabs(buf[i]);} h=fnv(buf,sizeof buf,h);}
  printf("dualsense_dsp(vol100) nx2=%d peak=%.4f hash=%016llx\n",nx,peak,h);
  unsigned char r142[142]; int rb=renhdrum_dualsense_dsp_build_bt_report(dsp,0xFF,r142); printf("  bt32 rc=%d\n",rb);
  static unsigned char r398[398]; int rr=renhdrum_dualsense_dsp_build_bt36_report(dsp,NULL,0,r398); printf("  bt36 rc=%d byte0=0x%02x\n",rr,r398[0]);
  renhdrum_dualsense_dsp_destroy(dsp); renhdrum_set_nx2_mode(0);}
 { RenHdcTriTrigger*t=renhdrum_tri_trigger_create(); unsigned char o[11]; unsigned long long h=H0; int ch=0;
   for(unsigned ms=0;ms<1500;ms+=5){float a=amp_at(ms); int r=renhdrum_tri_trigger_update(t,ms,200,a,160,a*0.8f,320,true,o); if(r==1){ch++;h=fnv(o,11,h);}}
   printf("tri_trigger changes=%d hash=%016llx\n",ch,h); renhdrum_tri_trigger_destroy(t);}
 { unsigned char o[47]; int r=renhdrum_dualsense_evaluate_triggers(0x0100F2C0115B6000ULL,true,true,true,300,20,o); printf("evaluate_triggers rc=%d hash=%016llx\n",r,fnv(o,47,H0));}
 { unsigned char b[8]; int r=renhdrum_encode_standard_packet(160,0.5f,320,0.4f,160,0.2f,320,0.1f,b); printf("encode_standard_packet rc=%d %02x%02x%02x%02x%02x%02x%02x%02x\n",r,b[0],b[1],b[2],b[3],b[4],b[5],b[6],b[7]);}
 renhdrum_store_destroy(st);
 return 0;
}
