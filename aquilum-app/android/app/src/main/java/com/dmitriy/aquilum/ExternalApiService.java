package com.dmitriy.aquilum;

import android.app.Service;
import android.content.Intent;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;

/**
 * Служба для обнаружения Aquilum без знания package name
 * ({@code queryIntentServices} по {@link ExternalApi#ACTION}) и для вызова API через binder.
 */
public class ExternalApiService extends Service {
    private final IBinder binder = new ApiBinder();

    @Override
    public IBinder onBind(Intent intent) {
        return binder;
    }

    public final class ApiBinder extends Binder {
        public String call(String token, String method, String arguments) {
            return ExternalApi.call(ExternalApiService.this, token, method, arguments);
        }

        @Override
        protected boolean onTransact(int code, Parcel data, Parcel reply, int flags) {
            if (code == 1) {
                data.enforceInterface(ExternalApi.ACTION);
                String token = data.readString();
                String method = data.readString();
                String arguments = data.readString();
                String json = call(token, method, arguments);
                reply.writeNoException();
                reply.writeString(json);
                return true;
            }
            return super.onTransact(code, data, reply, flags);
        }
    }

    /** Удобный helper для клиентов, которые не хотят писать AIDL. */
    public static Bundle info() {
        Bundle bundle = new Bundle();
        bundle.putInt("apiVersion", ExternalApi.API_VERSION);
        bundle.putString("action", ExternalApi.ACTION);
        bundle.putString("authority", ExternalApi.AUTHORITY);
        return bundle;
    }
}
