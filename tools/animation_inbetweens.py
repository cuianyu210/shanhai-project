"""Offline motion-compensated RGBA inbetweens. Never runs inside the game.

OpenCV DIS estimates both motion directions. Inverse warps move pixels towards
their intermediate position before premultiplied-alpha blending, including the
silhouette. This is not duplication of four pictures at a higher declared FPS.
"""
import cv2
import numpy as np
from PIL import Image


def premultiplied(image):
    a = np.asarray(image.convert('RGBA'), dtype=np.float32) / 255
    a[:, :, :3] *= a[:, :, 3:4]
    return a


class MotionPair:
    def __init__(self, first, second):
        self.first = premultiplied(first)
        self.second = premultiplied(second)
        h, w = self.first.shape[:2]
        self.x, self.y = np.meshgrid(np.arange(w, dtype=np.float32), np.arange(h, dtype=np.float32))
        def guide(a):
            rgb=a[:,:,:3]+(1-a[:,:,3:4])*.32
            # Texture and silhouette both contribute to correspondence.
            return cv2.cvtColor(np.uint8(np.clip(rgb*255,0,255)),cv2.COLOR_RGB2GRAY)
        a,b=guide(self.first),guide(self.second)
        solver=cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
        solver.setFinestScale(0)
        solver.setGradientDescentIterations(32)
        solver.setVariationalRefinementIterations(8)
        self.forward=solver.calc(a,b,None)
        self.backward=solver.calc(b,a,None)

    def warp(self, image, flow, fraction):
        # Invert y=x+t*flow(x), rather than treating forward flow as backward.
        mx,my=self.x.copy(),self.y.copy()
        for _ in range(5):
            field=cv2.remap(flow,mx,my,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
            mx=self.x-fraction*field[:,:,0]
            my=self.y-fraction*field[:,:,1]
        return cv2.remap(image,mx,my,cv2.INTER_LINEAR,borderMode=cv2.BORDER_CONSTANT)

    def frame(self,t):
        if t <= 0: mixed=self.first.copy()
        elif t >= 1: mixed=self.second.copy()
        else:
            a=self.warp(self.first,self.forward,t)
            b=self.warp(self.second,self.backward,1-t)
            mixed=a*(1-t)+b*t
        alpha=mixed[:,:,3:4]
        rgb=np.divide(mixed[:,:,:3],np.maximum(alpha,1/255))
        result=np.uint8(np.clip(np.concatenate([rgb,alpha],axis=2)*255,0,255))
        result[result[:,:,3]<3]=0
        return Image.fromarray(result)


def resample(keys, times, duration, fps, loop=False):
    """Sample authored pose times. Loop endpoint is implicit, never duplicated."""
    pairs={}
    frames=[]
    count=round(duration*fps)
    for index in range(count):
        # A nonloop ends at its final pose and holds it for the last sample.
        at=index/fps if loop else index/(count-1)*duration
        segment=min(np.searchsorted(times,at,side='right')-1,len(keys)-2)
        segment=max(0,int(segment))
        if segment not in pairs:pairs[segment]=MotionPair(keys[segment],keys[segment+1])
        t=(at-times[segment])/(times[segment+1]-times[segment])
        frames.append(pairs[segment].frame(float(np.clip(t,0,1))))
    return frames
